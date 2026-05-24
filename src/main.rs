use fs_lab::mem::{DirectoryHandle, Filesystem};

fn main() {
    let mut fs = Filesystem::new();

    {
        let mut root = DirectoryHandle(&mut fs.root);

        root.create("Cargo.lock".to_string(), String::new()).unwrap();
        root.create("Cargo.toml".to_string(), String::new()).unwrap();

        let mut src = root.create_dir("src".to_string()).unwrap();
        src.create("main.rs".to_string(), String::new()).unwrap();

        let mut target = root.create_dir("target".to_string()).unwrap();
        let mut debug = target.create_dir("debug".to_string()).unwrap();
        debug
            .create("twizzler".to_string(), String::new())
            .unwrap();
        let mut release = target.create_dir("release".to_string()).unwrap();
        release
            .create("twizzler".to_string(), String::new())
            .unwrap();
    }

    print!("{}", fs);
}
