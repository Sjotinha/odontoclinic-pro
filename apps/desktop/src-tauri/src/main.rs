// Em release no Windows, não abre console.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    odontoclinic_desktop_lib::run()
}
