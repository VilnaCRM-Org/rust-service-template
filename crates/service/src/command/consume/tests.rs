use some_module_domain::ExampleApiResourceCreated;

use super::*;

#[test]
fn the_events_of_the_example_context_have_a_handler() {
    let handlers = handlers().unwrap();

    assert!(handlers.get(ExampleApiResourceCreated::NAME).is_some());
}
