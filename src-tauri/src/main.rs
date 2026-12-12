#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    if !quantum_check_lib::updates::transaction::run_helper_if_requested() {
        quantum_check_lib::run();
    }
}
