fn main() {
    let words: Vec<String> = std::env::args().collect();
    println!("{}", words.len() == 0);
}
