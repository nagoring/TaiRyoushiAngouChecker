fn main() {
    let report = quantum_check_lib::diagnostics::diagnose("");
    println!(
        "{}",
        serde_json::to_string_pretty(&report).expect("serialize diagnostics")
    );
}
