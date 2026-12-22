#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arabic_profile;

fn main() {
    arabic_profile::init().expect("Cannot initialize isolated Arabic profile");
    rf_app::main();
}
