//! Lock de instância única, caixa de mensagem nativa, configuração do WebView2 Fixed Version
//! e ejeção segura de mídia removível.

use odontoclinic_shared::error::{codes, AppError, AppResult};
use std::path::Path;

// ---------------------------------------------------------------------------
// Resultado da tentativa de ejeção (compartilhado entre Windows e fallback)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct EjectOutcome {
    pub attempted: bool,
    pub ejected: bool,
    pub message: String,
}

// ---------------------------------------------------------------------------
// Instância única
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod imp {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::fs;
    use std::path::PathBuf;
    use std::ptr;
    use windows_sys::core::PCWSTR;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FlushFileBuffers, WriteFile, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE,
        OPEN_ALWAYS, OPEN_EXISTING,
    };

    // Constantes estáveis do Windows SDK (evitam depender de onde a crate as reexporta).
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};

    const ERROR_ALREADY_EXISTS: u32 = 183;
    const ERROR_SHARING_VIOLATION: u32 = 32;
    const ERROR_ACCESS_DENIED: u32 = 5;
    const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Guarda um handle exclusivo do arquivo `.instance.lock` e um mutex nomeado por pasta base.
    pub struct InstanceLock {
        file: HANDLE,
        mutex: HANDLE,
    }

    // Handles do kernel podem ser usados entre threads com segurança.
    unsafe impl Send for InstanceLock {}
    unsafe impl Sync for InstanceLock {}

    impl Drop for InstanceLock {
        fn drop(&mut self) {
            unsafe {
                if !self.mutex.is_null() {
                    CloseHandle(self.mutex);
                }
                if self.file != INVALID_HANDLE_VALUE && !self.file.is_null() {
                    CloseHandle(self.file);
                }
            }
        }
    }

    impl InstanceLock {
        pub fn acquire(base_dir: &Path, lock_file: &Path) -> AppResult<Self> {
            if let Some(parent) = lock_file.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| AppError::io(format!("Falha ao criar pasta do lock: {e}")))?;
            }

            // 1) Arquivo exclusivo: compartilhamento ZERO impede qualquer outro processo de abrir.
            let lock_wide = wide(&lock_file.to_string_lossy());
            let file = unsafe {
                CreateFileW(
                    lock_wide.as_ptr() as PCWSTR,
                    GENERIC_READ | GENERIC_WRITE,
                    0,
                    ptr::null(),
                    OPEN_ALWAYS,
                    FILE_ATTRIBUTE_NORMAL,
                    ptr::null_mut(),
                )
            };
            if file == INVALID_HANDLE_VALUE || file.is_null() {
                let err = unsafe { GetLastError() };
                if err == ERROR_SHARING_VIOLATION || err == ERROR_ACCESS_DENIED {
                    return Err(AppError::new(
                        codes::INSTANCE_LOCKED,
                        "O OdontoClinic Pro já está aberto a partir desta pasta. Feche a outra instância antes de continuar.",
                    ));
                }
                return Err(AppError::io(format!("Não foi possível criar o arquivo de lock (erro {err})")));
            }

            // Registra o PID no arquivo (conteúdo informativo; o lock real é o handle exclusivo).
            let pid_line = format!("pid={}\nbase={}\n", std::process::id(), base_dir.to_string_lossy());
            let mut written: u32 = 0;
            unsafe {
                WriteFile(file, pid_line.as_ptr(), pid_line.len() as u32, &mut written, ptr::null_mut());
                FlushFileBuffers(file);
            }

            // 2) Mutex nomeado derivado do caminho base (impede dupla abertura mesmo se o arquivo for contornado).
            let normalized = base_dir.to_string_lossy().replace('/', "\\").to_lowercase();
            let hash = Sha256::digest(normalized.as_bytes());
            let mut name = String::from(r"Local\OdontoClinicPro-");
            name.push_str(&hex::encode(&hash[..8]));
            let name_wide = wide(&name);
            let mutex = unsafe { CreateMutexW(ptr::null(), 0, name_wide.as_ptr() as PCWSTR) };
            if mutex.is_null() {
                let err = unsafe { GetLastError() };
                unsafe { CloseHandle(file) };
                return Err(AppError::io(format!("Não foi possível criar o mutex de instância (erro {err})")));
            }
            if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
                unsafe {
                    CloseHandle(mutex);
                    CloseHandle(file);
                }
                return Err(AppError::new(
                    codes::INSTANCE_LOCKED,
                    "O OdontoClinic Pro já está aberto a partir desta pasta. Feche a outra instância antes de continuar.",
                ));
            }

            Ok(Self { file, mutex })
        }
    }

    pub fn show_error_box(title: &str, message: &str) {
        let t = wide(title);
        let m = wide(message);
        unsafe {
            MessageBoxW(ptr::null_mut(), m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
        }
    }

    /// FSCTLs usados na ejeção (valores estáveis do Windows SDK).
    const FSCTL_LOCK_VOLUME: u32 = 0x0009_0018;
    const FSCTL_DISMOUNT_VOLUME: u32 = 0x0009_0020;
    const IOCTL_STORAGE_EJECT_MEDIA: u32 = 0x002D_4808;
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_REMOTE: u32 = 4;
    const DRIVE_CDROM: u32 = 5;

    /// Tenta ejetar com segurança o volume que contém `path`. Em discos fixos, apenas informa.
    pub fn eject_volume(path: &Path) -> EjectOutcome {
        use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumePathNameW};
        use windows_sys::Win32::System::IO::DeviceIoControl;

        let path_wide = wide(&path.to_string_lossy());
        let mut volume_buf = [0u16; 260];
        let ok = unsafe { GetVolumePathNameW(path_wide.as_ptr(), volume_buf.as_mut_ptr(), volume_buf.len() as u32) };
        if ok == 0 {
            return EjectOutcome {
                attempted: false,
                ejected: false,
                message: "Não foi possível identificar o volume de dados; os arquivos foram liberados.".into(),
            };
        }
        let len = volume_buf.iter().position(|c| *c == 0).unwrap_or(0);
        let root = String::from_utf16_lossy(&volume_buf[..len]);
        let bytes: Vec<u16> = root.encode_utf16().collect();
        if bytes.len() < 2 || bytes[1] != b':' as u16 || !(bytes[0] as u8).is_ascii_uppercase() {
            return EjectOutcome {
                attempted: false,
                ejected: false,
                message: format!("Volume '{root}' não é uma unidade removível ejetável; os arquivos foram liberados."),
            };
        }
        let drive_type = unsafe { GetDriveTypeW(bytes.as_ptr()) };
        if drive_type == DRIVE_FIXED|| drive_type == DRIVE_REMOTE {
            return EjectOutcome {
                attempted: false,
                ejected: false,
                message: format!(
                    "Os dados estão em um disco fixo/rede ({root}); não há mídia removível para ejetar. Os arquivos foram fechados e liberados."
                ),
            };
        }
        if drive_type != DRIVE_REMOVABLE && drive_type != DRIVE_CDROM {
            return EjectOutcome {
                attempted: false,
                ejected: false,
                message: format!("Tipo de unidade não suportado para ejeção automática ({root}). Feche o aplicativo e use 'Remover hardware com segurança' do Windows."),
            };
        }

        let letter = (bytes[0] as u8) as char;
        let device = format!(r"\\.\{letter}:");
        let device_wide = wide(&device);
        let handle = unsafe {
            CreateFileW(
                device_wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                ptr::null(),
                OPEN_EXISTING,
                0,
                ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            let err = unsafe { GetLastError() };
            return EjectOutcome {
                attempted: true,
                ejected: false,
                message: format!("Arquivos liberados, mas não foi possível abrir o volume {root} para ejeção (erro {err}). Use 'Remover hardware com segurança' do Windows."),
            };
        }

        let mut bytes_returned: u32 = 0;
        let (lock_ok, dismount_ok, eject_ok) = unsafe {
            let lock_ok =
                DeviceIoControl(handle, FSCTL_LOCK_VOLUME, ptr::null(), 0, ptr::null_mut(), 0, &mut bytes_returned, ptr::null_mut()) != 0;
            let dismount_ok = lock_ok
                && DeviceIoControl(handle, FSCTL_DISMOUNT_VOLUME, ptr::null(), 0, ptr::null_mut(), 0, &mut bytes_returned, ptr::null_mut()) != 0;
            let eject_ok = dismount_ok
                && DeviceIoControl(handle, IOCTL_STORAGE_EJECT_MEDIA, ptr::null(), 0, ptr::null_mut(), 0, &mut bytes_returned, ptr::null_mut()) != 0;
            CloseHandle(handle);
            (lock_ok, dismount_ok, eject_ok)
        };

        if eject_ok {
            EjectOutcome {
                attempted: true,
                ejected: true,
                message: "Volume removível ejetado com segurança. Você já pode retirar o pendrive.".into(),
            }
        } else {
            EjectOutcome {
                attempted: true,
                ejected: false,
                message: format!(
                    "Arquivos fechados e liberados, mas o Windows não concluiu a ejeção automática (lock={lock_ok}, dismount={dismount_ok}). Use 'Remover hardware com segurança' na bandeja do sistema antes de retirar o pendrive."
                ),
            }
        }
    }

    /// Se existir `runtime/` com WebView2 Fixed Version, aponta o WebView2 para ela antes do Tauri iniciar.
    pub fn configure_webview2_fixed_runtime(root: &Path) -> bool {
        if std::env::var_os("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER").is_some() {
            return false;
        }
        let runtime = root.join("runtime");
        let candidates = [runtime.join("msedgewebview2.exe"), runtime.join("WebView2 Fixed Version Runtime").join("msedgewebview2.exe")];
        for exe in candidates {
            if exe.is_file() {
                if let Some(dir) = exe.parent() {
                    std::env::set_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", dir);
                    return true;
                }
            }
        }
        // Procura um nível abaixo (ex.: runtime/159.0.4402.78/msedgewebview2.exe).
        if let Ok(entries) = fs::read_dir(&runtime) {
            let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            dirs.sort();
            for dir in dirs.into_iter().rev() {
                if dir.join("msedgewebview2.exe").is_file() {
                    std::env::set_var("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", &dir);
                    return true;
                }
            }
        }
        false
    }
}

// ---------------------------------------------------------------------------
// Fallback não-Windows (apenas para compilação cruzada; o produto é Windows)
// ---------------------------------------------------------------------------
#[cfg(not(windows))]
mod imp {
    use super::*;
    use std::fs::{File, OpenOptions};

    pub struct InstanceLock {
        _file: File,
    }

    impl InstanceLock {
        // `File::try_lock` é estável desde o Rust 1.89. Este fallback só é compilado fora do
        // Windows (desenvolvimento/CI em Linux e macOS com toolchain stable); o alvo principal
        // do produto, Windows, usa o módulo `imp` acima e não depende deste caminho.
        #[allow(clippy::incompatible_msrv)]
        pub fn acquire(_base_dir: &Path, lock_file: &Path) -> AppResult<Self> {
            if let Some(parent) = lock_file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let file = OpenOptions::new()
                .create(true)
                .read(true)
                .write(true)
                .truncate(false)
                .open(lock_file)?;
            file.try_lock().map_err(|_| {
                AppError::new(
                    codes::INSTANCE_LOCKED,
                    "O OdontoClinic Pro já está aberto a partir desta pasta. Feche a outra instância antes de continuar.",
                )
            })?;
            Ok(Self { _file: file })
        }
    }

    pub fn show_error_box(title: &str, message: &str) {
        eprintln!("{title}: {message}");
    }

    pub fn eject_volume(_path: &Path) -> EjectOutcome {
        EjectOutcome {
            attempted: false,
            ejected: false,
            message: "Ejeção automática disponível apenas no Windows; os arquivos foram liberados.".into(),
        }
    }

    pub fn configure_webview2_fixed_runtime(_root: &Path) -> bool {
        false
    }
}

pub use imp::{configure_webview2_fixed_runtime, eject_volume, show_error_box, InstanceLock};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_instance_is_blocked_until_first_is_dropped() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("Pendrive Odonto");
        let lock_file = base.join("data").join(".instance.lock");
        let first = InstanceLock::acquire(&base, &lock_file).unwrap();
        let second = InstanceLock::acquire(&base, &lock_file);
        assert!(second.is_err());
        assert_eq!(second.err().unwrap().code, codes::INSTANCE_LOCKED);
        drop(first);
        let third = InstanceLock::acquire(&base, &lock_file);
        assert!(third.is_ok(), "após liberar o lock, nova instância deve abrir");
    }

    #[test]
    fn different_folders_have_independent_locks() {
        let tmp = tempfile::tempdir().unwrap();
        let base1 = tmp.path().join("Pendrive A");
        let base2 = tmp.path().join("Pendrive B");
        let l1 = InstanceLock::acquire(&base1, &base1.join("data").join(".instance.lock")).unwrap();
        let l2 = InstanceLock::acquire(&base2, &base2.join("data").join(".instance.lock")).unwrap();
        drop(l1);
        drop(l2);
    }
}
