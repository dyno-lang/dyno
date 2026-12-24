struct Tree {
    children: Option<(Box<Tree>, Box<Tree>)>,
}

fn make(depth: i32) -> Tree {
    Tree { children: if depth > 0 { Some((Box::new(make(depth - 1)), Box::new(make(depth - 1)))) } else { None } }
}

fn count(t: &Tree) -> i64 {
    match &t.children {
        Some((l, r)) => 1 + count(l) + count(r),
        None => 1,
    }
}

fn main() {
    let mut total = 0;
    for _ in 0..400 {
        total += count(&make(14));
    }
    println!("{total}");
}
