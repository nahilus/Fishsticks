fn main() {
    for scene in 0..replay::scenes() {
        println!("{scene} {:016x}", replay::digest(scene));
    }
}
