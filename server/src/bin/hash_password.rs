use std::env;

fn main() {
    let password = env::args()
        .nth(1)
        .expect("usage: hash_password <password>");
    let hash = bcrypt::hash(&password, bcrypt::DEFAULT_COST).expect("failed to hash password");

    bcrypt::verify(&password, &hash).expect("generated hash failed verification");

    println!("{hash}");
}
