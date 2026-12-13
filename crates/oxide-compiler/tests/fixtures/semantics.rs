fn left_marker(value: bool) -> bool {
    value
}

fn right_marker(value: bool) -> bool {
    value
}

fn third_marker(value: bool) -> bool {
    value
}

fn observe(result: bool, state: bool) -> i16 {
    if result {
        if state { 3 } else { 1 }
    } else if state {
        2
    } else {
        0
    }
}

pub fn and_mutations(initial: bool, left: bool, right: bool) -> i16 {
    let mut state = initial;
    let result = (if true {
        state = !state;
        left_marker(left)
    } else {
        false
    }) && (if true {
        state = !state;
        right_marker(right)
    } else {
        false
    });
    observe(result, state)
}

pub fn or_mutations(initial: bool, left: bool, right: bool) -> i16 {
    let mut state = initial;
    let result = (if true {
        state = !state;
        left_marker(left)
    } else {
        false
    }) || (if true {
        state = !state;
        right_marker(right)
    } else {
        false
    });
    observe(result, state)
}

pub fn comparison_mutations(initial: bool, left: bool, right: bool) -> i16 {
    let mut state = initial;
    let result = (if left {
        state = !state;
        left_marker(state)
    } else {
        left_marker(state)
    }) == (if right {
        state = !state;
        right_marker(state)
    } else {
        right_marker(state)
    });
    observe(result, state)
}

fn combine(first: bool, second: bool, third: bool) -> bool {
    (first != second) == third
}

pub fn argument_mutations(initial: bool, left: bool, right: bool) -> i16 {
    let mut state = initial;
    let result = combine(
        left_marker(state),
        if left {
            state = !state;
            right_marker(state)
        } else {
            right_marker(state)
        },
        if right {
            state = !state;
            third_marker(state)
        } else {
            third_marker(state)
        },
    );
    observe(result, state)
}

pub fn scoped_returns(initial: bool, early: bool, branch: bool) -> i16 {
    let mut state = initial;
    let result = if branch {
        let inner = !state;
        if early {
            return observe(inner, state);
        }
        state = inner;
        state
    } else {
        let other = state;
        if early {
            return observe(other, !state);
        }
        !other
    };
    observe(result, state)
}

fn shadow_target() -> bool {
    true
}

pub fn initializer_call() -> bool {
    let shadow_target = shadow_target();
    shadow_target
}

pub fn case_distinct_locals(a: bool, A: bool) -> bool {
    a != A
}
