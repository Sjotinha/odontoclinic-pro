//! Integrações com o sistema operacional que não envolvem dados da clínica.

use odontoclinic_shared::error::{AppError, AppResult};

/// Abre uma URL externa permitida (apenas links do WhatsApp) no aplicativo padrão do sistema.
///
/// A URL é validada por prefixo e passada como argumento (sem shell), evitando injeção.
pub fn open_external_whatsapp_url(url: &str) -> AppResult<()> {
    if !(url.starts_with("https://wa.me/") || url.starts_with("https://api.whatsapp.com/")) {
        return Err(AppError::validation("URL externa não permitida"));
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
            .map_err(|e| AppError::io(format!("Não foi possível abrir o navegador padrão: {e}")))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| AppError::io(format!("Não foi possível abrir o navegador padrão: {e}")))?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| AppError::io(format!("Não foi possível abrir o navegador padrão: {e}")))?;
        Ok(())
    }
}

/// Envia um PDF salvo localmente para a impressora padrão do Windows usando o verbo "print".
///
/// Apenas arquivos `.pdf` existentes dentro da pasta de documentos do aplicativo são aceitos.
pub fn print_pdf_file(path: &str, allowed_dir: &std::path::Path) -> AppResult<()> {
    let candidate = std::path::Path::new(path);
    let canonical_file = std::fs::canonicalize(candidate)
        .map_err(|_| AppError::not_found("Arquivo do documento não encontrado"))?;
    let canonical_dir = std::fs::canonicalize(allowed_dir)
        .map_err(|_| AppError::io("Pasta de documentos indisponível"))?;
    if !canonical_file.starts_with(&canonical_dir) {
        return Err(AppError::validation("Arquivo fora da pasta de documentos do aplicativo"));
    }
    let is_pdf = canonical_file
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false);
    if !is_pdf {
        return Err(AppError::validation("Apenas arquivos PDF podem ser impressos"));
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let path_text = canonical_file.to_string_lossy().to_string();
        let verb = wide_null("print");
        let file = wide_null(&path_text);
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut::<std::ffi::c_void>() as HWND,
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (result as usize) <= 32 {
            return Err(AppError::io(format!(
                "Não foi possível iniciar a impressão do PDF (código {}). Verifique se há uma impressora instalada.",
                result as usize
            )));
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = canonical_file;
        Err(AppError::validation("Impressão disponível apenas no Windows"))
    }
}

#[cfg(target_os = "windows")]
fn wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_rejects_paths_outside_documents_dir() {
        let base = std::env::temp_dir().join("odonto-print-test");
        let docs = base.join("documents");
        let _ = std::fs::create_dir_all(&docs);
        let outside = base.join("fora.pdf");
        let _ = std::fs::write(&outside, b"%PDF-1.4");
        let err = print_pdf_file(&outside.to_string_lossy(), &docs).unwrap_err();
        assert_eq!(err.code, "VALIDATION");
        let txt_inside = docs.join("arquivo.txt");
        let _ = std::fs::write(&txt_inside, b"nao e pdf");
        let err2 = print_pdf_file(&txt_inside.to_string_lossy(), &docs).unwrap_err();
        assert_eq!(err2.code, "VALIDATION");
        let missing = docs.join("nao-existe.pdf");
        let err3 = print_pdf_file(&missing.to_string_lossy(), &docs).unwrap_err();
        assert_eq!(err3.code, "NOT_FOUND");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn only_whatsapp_urls_are_allowed() {
        assert_eq!(
            open_external_whatsapp_url("https://exemplo.com").unwrap_err().code,
            "VALIDATION"
        );
        assert_eq!(
            open_external_whatsapp_url("file:///C:/Windows/System32/calc.exe").unwrap_err().code,
            "VALIDATION"
        );
        assert_eq!(
            open_external_whatsapp_url("https://wa.me.evil.com/5511999999999").unwrap_err().code,
            "VALIDATION"
        );
    }
}
