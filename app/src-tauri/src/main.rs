// Do not open a console window next to the app in a release build on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    fm_app_lib::run()
}
