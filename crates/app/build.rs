//! Gives the Windows program its icon, name and version. The Mac app gets them
//! from `build-app.sh`.

fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    // Only Windows' own tools can put them into a program.
    if cfg!(windows) {
        winresource::WindowsResource::new()
            .set_icon("icon.ico")
            .set("ProductName", "Runpukone")
            .set("FileDescription", "Runpukone")
            .compile()
            .expect("the icon can be put into the program");
    }
}
