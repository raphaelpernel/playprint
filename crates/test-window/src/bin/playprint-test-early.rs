//! Stands for a setup that dies before it does anything, during the real Windows
//! validation of the updates. It shows nothing and ends at once. Never shipped.
#![windows_subsystem = "windows"]

fn main() {
    std::process::exit(1);
}
