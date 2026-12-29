//! The screens an application has gone through. Back returns to the one before, and from the
//! first leaves the application, as every application should behave.

/// Never empty: the first screen stays.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stack<S> {
    first: S,
    above: Vec<S>,
}

impl<S> Stack<S> {
    pub fn new(first: S) -> Self {
        Self {
            first,
            above: Vec::new(),
        }
    }

    /// The screen showing.
    pub fn current(&self) -> &S {
        self.above.last().unwrap_or(&self.first)
    }

    pub fn push(&mut self, screen: S) {
        self.above.push(screen);
    }

    /// Returns to the screen before. `false` from the first, which is what [`crate::App::back`]
    /// is to answer then.
    pub fn pop(&mut self) -> bool {
        self.above.pop().is_some()
    }

    /// Returns to the first screen.
    pub fn home(&mut self) {
        self.above.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_ends_at_the_first_screen() {
        let mut stack = Stack::new(0);
        stack.push(1);
        stack.push(2);
        assert_eq!(*stack.current(), 2);
        assert!(stack.pop() && stack.pop());
        assert_eq!(*stack.current(), 0);
        assert!(!stack.pop());
    }
}
