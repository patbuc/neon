use crate::common::*;
use std::rc::Rc;
use std::thread;

fn array_chain(links: usize, innermost: Value) -> Value {
    let mut head = innermost;
    for _ in 0..links {
        head = Value::new_array(vec![head]);
    }
    head
}

#[test]
fn frees_a_deep_chain() {
    let sentinel = Rc::new(ObjString::new("sentinel".to_string()));
    let chain = array_chain(10_000, Value::String(Rc::clone(&sentinel)));
    drop(chain);
    assert_eq!(1, Rc::strong_count(&sentinel));
}

#[test]
fn frees_a_deep_chain_on_a_small_stack() {
    // A bounded free needs about 100 KiB here; one nested drain per 100
    // links would need over 1.5 MiB.
    let freer = thread::Builder::new()
        .stack_size(384 * 1024)
        .spawn(|| drop(array_chain(300_000, Value::Nil)))
        .unwrap();
    freer.join().unwrap();
}
