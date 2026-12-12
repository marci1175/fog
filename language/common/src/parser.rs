use std::{
    cell::RefCell, collections::HashMap, ops::Add, path::PathBuf, rc::Rc, sync::atomic::AtomicUsize,
};

use anyhow::Result;
use bimap::BiMap;
use indexmap::IndexMap;
use inkwell::{FloatPredicate, IntPredicate, attributes::Attribute};
use strum::{EnumDiscriminants, EnumTryAs};
use strum_macros::Display;

use crate::{
    analyzer::ResolvedItemReference,
    error::{SpanInfo, Spanned, codegen::CodeGenError, parser::ParserError, syntax::SyntaxError},
    imports::{ExternalDeclerationType, ImportType},
    items::{OrdMap, OrdSet, Type, TypeDiscriminants, Value},
    tokenizer::{Token, TokenDiscriminants},
};
use std::hash::Hash;

/// Helper trait for types lookingto implement a buffer-like stream.
pub trait Streamable<T>
{
    /// Peeks the nth next token from the stream.
    /// Since nth is an [`isize`] it can peek both backwards and forwards.
    fn peek(&self, nth: isize) -> Option<&T>;
    fn peek_next(&self) -> Option<&T>;
    fn len(&self) -> usize;
    fn stream_idx(&self) -> usize;

    /// Returns the next item from the stream.
    fn consume(&mut self) -> Option<&T>;

    /// This function only returns the item, if it equals the discriminant. If it does not it returns the error provided.
    fn try_consume_match<E: Clone, D>(&mut self, error: E, discriminant: &D) -> Result<&T, E>
    where
        T: PartialEq<D>;

    /// Returns true if the pattern matches the next `n` tokens in the stream.
    fn try_match_pattern<D>(&self, pattern: &[D]) -> bool
    where
        T: PartialEq<D>;

    /// The fetching should be non-inclusive.
    /// The function should consume the `nth` next tokens.
    fn consume_bulk(&mut self, nth: usize) -> Option<&[T]>;

    /// The fetching should be non-inclusive.
    /// The function should return the `nth` next tokens, but shouldnt increment the internal index.
    fn peek_bulk(&self, nth: usize) -> Option<&[T]>;

    fn decrement_cursor(&mut self, num: usize);

    /// Peeks the rest of the stream.
    fn peek_remainder(&self) -> Option<&[T]>;

    /// Returns the last consumed item of the stream.
    fn get_last_consumed(&self) -> Option<&T>;

    /// Calls the closure passed in, if that closure returns true, the stream will return the index of the item the closure returned true to.
    /// The function does not consume tokens.
    fn map_next_pos<'a, F: FnMut(&'a T) -> bool>(&'a self, check: F) -> Option<usize>
    where
        T: 'a;

    /// Create a child iterator, which has its own internal index and holds a reference for their owner's index.
    /// When incrementing the child's index it also increments the parent's index. However, the child only holds the amount of tokens it was provided with.
    fn child_iterator_bulk<'child>(&'child mut self, nth: usize) -> Option<StreamChild<'child, T>>;
}

/// Creates a child iterator until the entered [`TokenDiscriminantsBase`] matches.
pub fn child_iterator_until<'child, T: Streamable<Spanned<Token>>>(
    s: &'child mut T,
    until: &TokenDiscriminants,
    err: ParserError,
) -> Result<StreamChild<'child, Spanned<Token>>>
{
    Ok(s.child_iterator_bulk(
        s.map_next_pos(|element| element.get_inner() == until)
            .ok_or(err)?,
    )
    .ok_or(ParserError::EOF)?)
}

/// Stores the index of the cursor in the time this checkpoint was captured.
pub struct StreamCheckpoint
{
    idx: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Stream<T>
{
    buffer: Vec<T>,
    idx_stack: Rc<RefCell<Vec<usize>>>,
}

impl<T> Stream<T>
{
    pub fn new(tokens: Vec<T>) -> Self
    {
        Self {
            buffer: tokens,
            idx_stack: Rc::new(RefCell::new(vec![0])),
        }
    }

    pub fn create_checkpoint(&self) -> StreamCheckpoint
    {
        StreamCheckpoint {
            idx: self.idx_stack.borrow()[0],
        }
    }

    pub fn load_checkpoint(&mut self, checkpoint: StreamCheckpoint)
    {
        self.idx_stack.borrow_mut()[0] = checkpoint.idx;
    }

    pub fn tokens_mut(&mut self) -> &mut Vec<T>
    {
        &mut self.buffer
    }

    pub const fn len(&self) -> usize
    {
        self.buffer.len()
    }

    pub const fn is_empty(&self) -> bool
    {
        self.buffer.is_empty()
    }

    fn idx(&self) -> usize
    {
        self.idx_stack.borrow()[0]
    }

    fn increment(&self, amount: usize)
    {
        self.idx_stack.borrow_mut()[0] += amount;
    }

    fn decrement(&self, amount: usize)
    {
        let mut stack = self.idx_stack.borrow_mut();
        stack[0] = stack[0].saturating_sub(amount);
    }
}

impl<T> Streamable<T> for Stream<T>
{
    fn len(&self) -> usize
    {
        self.buffer.len()
    }

    fn stream_idx(&self) -> usize
    {
        self.idx()
    }

    /// Decrements iternal cursor, if the result would be a negative the index is zeroed.
    fn decrement_cursor(&mut self, num: usize)
    {
        self.decrement(num);
    }

    fn peek(&self, nth: isize) -> Option<&T>
    {
        self.idx()
            .checked_add_signed(nth)
            .and_then(|idx| self.buffer.get(idx))
    }

    fn peek_next(&self) -> Option<&T>
    {
        self.buffer.get(self.idx())
    }

    /// This does not remove the token from the list, therefor it is O(1).
    /// The function only increments an internal index.
    fn consume(&mut self) -> Option<&T>
    {
        let query = self.buffer.get(self.idx())?;
        self.increment(1);
        Some(query)
    }

    /// This does not remove the token from the list, therefor it is O(1).
    /// The function only increments an internal index.
    /// If the tokenstream does not have any more items left, this function will return the provided error.
    fn try_consume_match<E: Clone, D>(&mut self, error: E, discriminant: &D) -> Result<&T, E>
    where
        T: PartialEq<D>,
    {
        let query = self.buffer.get(self.idx()).ok_or(error.clone())?;

        self.increment(1);

        if query != discriminant {
            return Err(error);
        }

        Ok(query)
    }

    /// Returns true if the pattern matches the next `n` tokens in the stream.
    fn try_match_pattern<D>(&self, pattern: &[D]) -> bool
    where
        T: PartialEq<D>,
    {
        pattern
            .iter()
            .enumerate()
            .all(|(idx, tkn)| self.buffer.get(self.idx() + idx).is_some_and(|x| x == tkn))
    }

    /// This does not remove the token from the list, therefor it is O(1).
    /// The function only increments an internal index.
    /// The fetching is non-inclusive.
    fn consume_bulk(&mut self, nth: usize) -> Option<&[T]>
    {
        let query = self.buffer.get(self.idx()..self.idx() + nth)?;
        self.increment(nth);
        Some(query)
    }

    fn peek_bulk(&self, nth: usize) -> Option<&[T]>
    {
        let query = self.buffer.get(self.idx()..self.idx() + nth)?;
        Some(query)
    }

    /// Peeks the rest of the [`TokenStream`].
    fn peek_remainder(&self) -> Option<&[T]>
    {
        self.buffer.get(self.idx()..)
    }
    /// Returns None if none were consumed or if there arent any tokens left in the buffer.
    fn get_last_consumed(&self) -> Option<&T>
    {
        let idx = self.idx().checked_sub(1)?;
        self.buffer.get(idx)
    }

    /// Calls the closure passed in, if that closure returns true, the stream will return the index of the item the closure returned true to.
    /// The function does not consume tokens.
    fn map_next_pos<'a, F: FnMut(&'a T) -> bool>(&'a self, mut check: F) -> Option<usize>
    {
        for (idx, e) in self.buffer.iter().skip(self.idx()).enumerate() {
            if (check)(e) {
                return Some(idx);
            }
        }

        None
    }

    /// Create a child iterator, which has its own internal index and holds a reference for their owner's index.
    /// When incrementing the child's index it also increments the parent's index. However, the child only holds the amount of tokens it was provided with.
    fn child_iterator_bulk<'child>(&'child mut self, nth: usize) -> Option<StreamChild<'child, T>>
    {
        let start = self.idx();
        self.buffer.get(start..start + nth).map(|buffer| {
            self.idx_stack.borrow_mut().push(0);
            let depth = self.idx_stack.borrow().len() - 1;
            StreamChild {
                buffer,
                depth,
                idx_stack: Rc::clone(&self.idx_stack),
            }
        })
    }
}

#[derive(Debug)]
pub struct StreamChild<'owner, T>
{
    buffer: &'owner [T],
    depth: usize,
    idx_stack: Rc<RefCell<Vec<usize>>>,
}

impl<'owner, T> StreamChild<'owner, T>
{
    fn local_idx(&self) -> usize
    {
        self.idx_stack.borrow()[self.depth]
    }

    fn increment_all(&self, amount: usize)
    {
        let mut stack = self.idx_stack.borrow_mut();
        for i in 0..=self.depth {
            stack[i] += amount;
        }
    }

    fn decrement_all(&self, amount: usize)
    {
        let mut stack = self.idx_stack.borrow_mut();
        for i in 0..=self.depth {
            stack[i] = stack[i].saturating_sub(amount);
        }
    }

    pub fn owner_idx(&self) -> usize
    {
        // depth - 1 is the immediate parent
        if self.depth > 0 {
            self.idx_stack.borrow()[self.depth - 1]
        }
        else {
            self.idx_stack.borrow()[0]
        }
    }
}

impl<'owner, T> Drop for StreamChild<'owner, T>
{
    fn drop(&mut self)
    {
        self.idx_stack.borrow_mut().pop();
    }
}

impl<'owner, T> Streamable<T> for StreamChild<'owner, T>
{
    fn len(&self) -> usize
    {
        self.buffer.len()
    }

    fn stream_idx(&self) -> usize
    {
        self.local_idx()
    }

    fn peek(&self, nth: isize) -> Option<&T>
    {
        self.local_idx()
            .checked_add_signed(nth)
            .and_then(|idx| self.buffer.get(idx))
    }

    fn peek_next(&self) -> Option<&T>
    {
        self.buffer.get(self.local_idx())
    }

    /// This does not remove the token from the list, therefor it is O(1).
    /// The function only increments an internal index.
    fn consume(&mut self) -> Option<&T>
    {
        let query = self.buffer.get(self.local_idx())?;
        self.increment_all(1);
        Some(query)
    }

    /// This does not remove the token from the list, therefor it is O(1).
    /// The function only increments an internal index.
    /// If the tokenstream does not have any more items left, this function will return the provided error.
    fn try_consume_match<E: Clone, D>(&mut self, error: E, discriminant: &D) -> Result<&T, E>
    where
        T: PartialEq<D>,
    {
        let query = self.buffer.get(self.local_idx()).ok_or(error.clone())?;

        self.increment_all(1);

        if query != discriminant {
            return Err(error);
        }

        Ok(query)
    }

    /// Returns true if the pattern matches the next `n` tokens in the stream.
    fn try_match_pattern<D>(&self, pattern: &[D]) -> bool
    where
        T: PartialEq<D>,
    {
        let idx = self.local_idx();
        pattern
            .iter()
            .enumerate()
            .all(|(i, tkn)| self.buffer.get(idx + i).is_some_and(|x| x == tkn))
    }

    /// This does not remove the token from the list, therefor it is O(1).
    /// The function only increments an internal index.
    /// The fetching is non-inclusive.
    fn consume_bulk(&mut self, nth: usize) -> Option<&[T]>
    {
        let idx = self.local_idx();
        let query = self.buffer.get(idx..idx + nth)?;
        self.increment_all(nth);
        Some(query)
    }

    fn peek_bulk(&self, nth: usize) -> Option<&[T]>
    {
        let idx = self.local_idx();
        self.buffer.get(idx..idx + nth)
    }

    /// Decrement the cursor by `num`. If `num > self.idx` the internal index is zeroed.
    fn decrement_cursor(&mut self, num: usize)
    {
        self.decrement_all(num);
    }

    /// Peeks the rest of the [`TokenStream`].
    fn peek_remainder(&self) -> Option<&[T]>
    {
        self.buffer.get(self.local_idx()..)
    }

    /// Returns None if none were consumed or if there arent any tokens left in the buffer.
    fn get_last_consumed(&self) -> Option<&T>
    {
        let idx = self.local_idx().checked_sub(1)?;
        self.buffer.get(idx)
    }

    /// Calls the closure passed in, if that closure returns true, the stream will return the index of the item the closure returned true to.
    /// The function does not consume tokens.
    fn map_next_pos<'a, F: FnMut(&'a T) -> bool>(&'a self, mut check: F) -> Option<usize>
    where
        T: 'a,
    {
        for (idx, e) in self.buffer.iter().skip(self.local_idx()).enumerate() {
            if (check)(e) {
                return Some(idx);
            }
        }

        None
    }

    /// Create a child iterator, which has its own internal index and holds a reference for their owner's index.
    /// When incrementing the child's index it also increments the parent's index. However, the child only holds the amount of tokens it was provided with.
    fn child_iterator_bulk<'child>(&'child mut self, nth: usize) -> Option<StreamChild<'child, T>>
    {
        let start = self.local_idx();
        self.buffer.get(start..start + nth).map(|buffer| {
            self.idx_stack.borrow_mut().push(0);
            let depth = self.idx_stack.borrow().len() - 1;
            StreamChild {
                buffer,
                depth,
                idx_stack: Rc::clone(&self.idx_stack),
            }
        })
    }
}

/// Allows us to create associations based on values.
/// This type stores an internal map, and gives a unique id to every unique value.
#[derive(Debug, Default, Clone)]
pub struct Interner<VALUE: Eq + Hash>
{
    /// A BiMap which allows us to look up values from both the left and right side.
    internal_map: BiMap<VALUE, NAMEID>,

    /// This is basically an ID generator for every value.
    /// Every value unique value inserted gets a new ID which is unique to that specific value.
    internal_id: usize,
}

impl<VALUE: Eq + Hash> Interner<VALUE>
{
    pub fn new() -> Self
    {
        Self {
            internal_map: BiMap::new(),
            internal_id: 0,
        }
    }

    pub fn lookup_value(&self, value: &VALUE) -> Option<&ID>
    {
        self.internal_map.get_by_left(value)
    }

    pub fn lookup_id(&self, id: &ID) -> Option<&VALUE>
    {
        self.internal_map.get_by_right(id)
    }

    pub fn insert_or_get_association(&mut self, value: VALUE) -> ID
    {
        if let Some(right) = self.internal_map.get_by_left(&value) {
            *right
        }
        else {
            self.internal_id += 1;

            let curr_id = self.internal_id;

            self.internal_map.insert(value, curr_id);

            curr_id
        }
    }

    pub fn remove_association_by_value(&mut self, value: &VALUE) -> Option<(VALUE, usize)>
    {
        self.internal_map.remove_by_left(value)
    }

    pub fn remove_association_by_id(&mut self, id: &ID) -> Option<(VALUE, usize)>
    {
        self.internal_map.remove_by_right(id)
    }
}

type ID = usize;
type NAMEID = usize;
type SCOPEID = usize;

/// This custom map enables a memory efficient way of managing items and their respective scopes.
/// This is achieved by the use of interning for both the name and the scope of the item present in the map.
#[derive(Debug, Default, Clone)]
pub struct PathMap<SCOPE: Eq + Hash, NAME: Eq + Hash, ITEM>
{
    /// The function that are contained in this map.
    /// The `PATH` must be unqiue to every function.
    /// A <PATH>'s last item is the function name.
    scopes: IndexMap<SCOPEID, IndexMap<NAMEID, ITEM>>,

    // The reason why the name and the scope interners are separate is so that the scope can have a different type to the name interner
    /// Item name interner
    name_interner: Interner<NAME>,

    /// Item scope interner
    scope_interner: Interner<SCOPE>,
}

/// Allows us to specify the method we want to remove a key from a map.
pub enum RemoveType
{
    /// See [`indexmap::IndexMap::swap_remove`] for more documentation.
    Swap,
    /// See [`indexmap::IndexMap::shift_remove`] for more documentation.
    Shift,
}

impl<SCOPE: Eq + Hash, NAME: Hash + Eq, ITEM> PathMap<SCOPE, NAME, ITEM>
{
    pub fn new() -> Self
    {
        Self {
            scopes: IndexMap::new(),
            name_interner: Interner::new(),
            scope_interner: Interner::new(),
        }
    }

    /// If a key is inserted with this method, it first checks if that path is already present in the map.
    /// If it is present it will not overwrite the map's field, instead it will return the passed in function.
    /// The function also increment the function's counter in the namespace map.
    pub fn try_insert(&mut self, scope: SCOPE, value: ITEM, name: NAME) -> Option<&ITEM>
    {
        let name_id = self.name_interner.insert_or_get_association(name);
        let scope_id = self.scope_interner.insert_or_get_association(scope);

        let item_scope = self.scopes.entry(scope_id).or_default();

        let already_present = item_scope.contains_key(&name_id);

        if !already_present {
            item_scope.insert(name_id, value);
        }

        if already_present {
            self.scopes.get(&scope_id).unwrap().get(&name_id)
        }
        else {
            None
        }
    }

    /// If a key is inserted with this function, it will automaticly overwrite the value paired to the specified key.
    /// The returned value is the overwritten value of the map.
    /// If the function returns [`None`], it means that the key we inserted was not present in the map.
    /// The function also increment the function's counter in the namespace map.
    pub fn insert(&mut self, scope: SCOPE, name: NAME, value: ITEM) -> Option<ITEM>
    {
        let name_id = self.name_interner.insert_or_get_association(name);
        let scope_id = self.scope_interner.insert_or_get_association(scope);

        // Try to fetch the correct scope for the function.

        if let Some(scope) = self.scopes.get_mut(&scope_id) {
            scope.insert(name_id, value)
        }
        else {
            self.scopes.insert(scope_id, IndexMap::new());
            let scope = self.scopes.get_mut(&scope_id).unwrap();

            scope.insert(name_id, value)
        }
    }

    /// Shows if a function's name was ever present in the map. (The interner never removes unused names.)
    pub fn contains_name(&self, name: NAME) -> bool
    {
        self.name_interner.lookup_value(&name).is_some()
    }

    pub fn contains_function(&self, scope: SCOPE, name: NAME) -> bool
    {
        (|| {
            let scope_id = self.scope_interner.lookup_value(&scope)?;
            let name_id = self.name_interner.lookup_value(&name)?;

            self.scopes.get(scope_id)?.get(name_id)
        })()
        .is_some()
    }

    pub fn contains_scope(&self, scope: &SCOPE) -> bool
    {
        self.scope_interner.lookup_value(scope).is_some()
    }

    pub fn get_item(&self, scope: &SCOPE, name: &NAME) -> Option<&ITEM>
    {
        let scope_id = self.scope_interner.lookup_value(scope)?;

        self.scopes.get(scope_id).and_then(|scope| {
            let name_id = self.name_interner.lookup_value(name)?;
            scope.get(name_id)
        })
    }

    pub fn get_scope(&self, scope: &SCOPE) -> Option<&IndexMap<NAMEID, ITEM>>
    {
        self.scopes.get(self.scope_interner.lookup_value(scope)?)
    }

    pub fn get_item_by_idx(&self, idx: usize, name: NAME) -> Option<(&SCOPE, &ITEM)>
    {
        self.scopes
            .get_index(idx)
            .and_then(|(path, scope)| -> Option<_> {
                Some((
                    self.scope_interner.lookup_id(path)?,
                    scope.get(self.name_interner.lookup_value(&name)?)?,
                ))
            })
    }

    pub fn get_name_from_id(&self, id: &NAMEID) -> Option<&NAME>
    {
        self.name_interner.lookup_id(id)
    }

    pub fn remove_scope(
        &mut self,
        scope: SCOPE,
        remove_type: RemoveType,
    ) -> Option<(SCOPEID, IndexMap<NAMEID, ITEM>)>
    {
        let id = self.scope_interner.lookup_value(&scope)?;

        // Remove the function definition on the specified path
        {
            // Remove the function the specified way
            match remove_type {
                RemoveType::Swap => self.scopes.swap_remove(id),
                RemoveType::Shift => self.scopes.shift_remove(id),
            }
        }
        .map(|scope| (*id, scope))
    }

    pub fn remove_item(
        &mut self,
        scope: SCOPE,
        name: NAME,
        remove_type: RemoveType,
    ) -> Option<(NAMEID, ITEM)>
    {
        let scope = self
            .scopes
            .get_mut(self.scope_interner.lookup_value(&scope)?)?;
        let name_id = self.name_interner.lookup_value(&name)?;

        let removed_item = match remove_type {
            RemoveType::Swap => scope.swap_remove(name_id),
            RemoveType::Shift => scope.shift_remove(name_id),
        }?;

        Some((*name_id, removed_item))
    }

    pub fn iter_mut(&mut self) -> PathMapIteratorMut<'_, SCOPE, NAME, ITEM>
    {
        PathMapIteratorMut {
            outer_iter: self.scopes.iter_mut(),
            inner_iter: None,
            current_scope: None,
            scope_interner: &self.scope_interner,
            name_interner: &self.name_interner,
        }
    }

    pub fn iter(&self) -> PathMapIterator<'_, SCOPE, NAME, ITEM>
    {
        PathMapIterator {
            outer_iter: self.scopes.iter(),
            inner_iter: None,
            current_scope: None,
            scope_interner: &self.scope_interner,
            name_interner: &self.name_interner,
        }
    }

    pub fn get_scopes(&self) -> bimap::hash::LeftValues<'_, SCOPE, usize>
    {
        self.scope_interner.internal_map.left_values()
    }

    pub fn get_names(&self) -> bimap::hash::LeftValues<'_, NAME, usize>
    {
        self.name_interner.internal_map.left_values()
    }

    pub fn len(&self) -> usize
    {
        self.scopes.len()
    }
}

pub struct PathMapIterator<'a, SCOPE: Eq + Hash, NAME: Eq + Hash, ITEM>
{
    outer_iter: indexmap::map::Iter<'a, SCOPEID, IndexMap<NAMEID, ITEM>>,
    inner_iter: Option<indexmap::map::Iter<'a, NAMEID, ITEM>>,
    current_scope: Option<&'a SCOPE>,
    scope_interner: &'a Interner<SCOPE>,
    name_interner: &'a Interner<NAME>,
}

impl<'a, SCOPE: Eq + Hash, NAME: Eq + Hash, ITEM> Iterator
    for PathMapIterator<'a, SCOPE, NAME, ITEM>
{
    type Item = (&'a SCOPE, &'a NAME, &'a ITEM);

    fn next(&mut self) -> Option<Self::Item>
    {
        loop {
            // Try to pull the next item out of the current scope's inner map.
            if let Some(inner) = self.inner_iter.as_mut()
                && let Some((name_id, item)) = inner.next()
            {
                let name = self.name_interner.lookup_id(name_id).unwrap();
                let scope = self.current_scope.unwrap();
                return Some((scope, name, item));
            }

            // Current scope exhausted (or we haven't started) - advance to the next scope.
            let (scope_id, inner_map) = self.outer_iter.next()?;
            self.current_scope = Some(self.scope_interner.lookup_id(scope_id).unwrap());
            self.inner_iter = Some(inner_map.iter());
        }
    }
}

pub struct PathMapIteratorMut<'a, SCOPE: Eq + Hash, NAME: Eq + Hash, ITEM>
{
    outer_iter: indexmap::map::IterMut<'a, SCOPEID, IndexMap<NAMEID, ITEM>>,
    inner_iter: Option<indexmap::map::IterMut<'a, NAMEID, ITEM>>,
    current_scope: Option<&'a SCOPE>,
    scope_interner: &'a Interner<SCOPE>,
    name_interner: &'a Interner<NAME>,
}

impl<'a, SCOPE: Eq + Hash, NAME: Eq + Hash, ITEM> Iterator
    for PathMapIteratorMut<'a, SCOPE, NAME, ITEM>
{
    type Item = (&'a SCOPE, &'a NAME, &'a mut ITEM);

    fn next(&mut self) -> Option<Self::Item>
    {
        loop {
            // Try to pull the next item out of the current scope's inner map.
            if let Some(inner) = self.inner_iter.as_mut()
                && let Some((name_id, item)) = inner.next()
            {
                let name = self.name_interner.lookup_id(name_id).unwrap();
                let scope = self.current_scope.unwrap();
                return Some((scope, name, item));
            }

            // Current scope exhausted (or we haven't started) - advance to the next scope.
            let (scope_id, inner_map) = self.outer_iter.next()?;
            self.current_scope = Some(self.scope_interner.lookup_id(scope_id).unwrap());
            self.inner_iter = Some(inner_map.iter_mut());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FunctionCall
{
    pub identifier: Box<Spanned<StatementVariant>>,
    pub arguments: OrdMap<
        // A function's arguments can be identified by its position in the function call, or if the argument is named
        FunctionArgumentIdentifier<String, usize>,
        Box<Spanned<StatementVariant>>,
    >,
}

#[derive(Debug, Clone, Display, strum_macros::EnumTryAs, PartialEq, Eq, Hash)]
pub enum StatementVariant
{
    /// This is a statement that only the compiler itself can produce at analysis or codegen.
    /// This statement is a checked reference for a variable or function. (ie. The compiler has verified the exsistence of whatever this is pointing to.)
    /// Its basically a checked version of a basic reference.
    InternalCheckedReference
    {
        /// The identifier/string of the referenced item
        identifier: String,
        /// The actual referenced item
        referenced_item: Box<ResolvedItemReference>,
    },

    NewVariable
    {
        variable_name: String,
        variable_type: Box<Type>,
        variable_value: Box<Spanned<StatementVariant>>,
        variable_id: UniqueId,
        is_mutable: bool,
    },

    /// This is the token for referencing an item via an identifier (could be a variable or function or whatever, this is resolved at analysis and turned into a [`StatementVariant::InternalCheckedReference`])
    BasicReference
    {
        identifier: String,
    },

    ArrayReference
    {
        variable_reference: Box<Spanned<StatementVariant>>,
        index: Box<Spanned<StatementVariant>>,
    },

    FieldAccess
    {
        variable_reference: Box<Spanned<StatementVariant>>,
        field_name: String,
    },

    Value(Box<Value>),

    TypeCast(Box<Spanned<StatementVariant>>, Box<Type>),

    MathematicalExpression
    {
        lhs: Box<Spanned<StatementVariant>>,
        symbol: MathematicalSymbol,
        rhs: Box<Spanned<StatementVariant>>,
    },

    NegateValue(Box<Spanned<StatementVariant>>),

    FunctionCall(FunctionCall),

    /// The first ParsedToken is the parsedtoken referencing some kind of variable reference (Does not need to be a `VariableReference`), basicly anything.
    /// The second is the value we are setting this variable.
    SetValue
    {
        receiver: Box<Spanned<StatementVariant>>,
        value: Box<Spanned<StatementVariant>>,
    },

    ModifyValueArithmetic
    {
        receiver: Box<Spanned<StatementVariant>>,
        symbol: MathematicalSymbol,
        value: Box<Spanned<StatementVariant>>,
    },

    ReturnValue
    {
        value: Box<Option<Spanned<StatementVariant>>>,
    },

    Comparison
    {
        lhs: Box<Spanned<StatementVariant>>,
        ord: Order,
        rhs: Box<Spanned<StatementVariant>>,
    },

    /// Both lhs and rhs must resolve to a boolean value
    LogicalOperation
    {
        lhs: Box<Spanned<StatementVariant>>,
        op: LogicalOperator,
        rhs: Box<Spanned<StatementVariant>>,
    },

    If(Box<If>),

    /// This should in theory work as a standalone function body.
    /// The returned type of this block is set by its environment.
    /// All variables created in the scope that this exists in, should remain valid in the block.
    CodeBlock(Vec<Spanned<StatementVariant>>),

    Grouping
    {
        inner_expr: Box<Spanned<StatementVariant>>,
    },

    Loop(Vec<Spanned<StatementVariant>>),

    While
    {
        condition: Box<Spanned<StatementVariant>>,
        body: Branch,
    },

    ControlFlow(ControlFlowType),

    ArrayInitialization
    {
        values: Vec<Spanned<StatementVariant>>,
    },

    GetPointerTo(Box<Spanned<StatementVariant>>),

    DerefPointer(Box<Spanned<StatementVariant>>),
}

impl Spanned<StatementVariant>
{
    pub fn map_mut_child_statements<FN: FnMut(&mut Self) -> anyhow::Result<bool>>(
        &mut self,
        closure: &mut FN,
    ) -> anyhow::Result<()>
    {
        // Call the closure on the current statement
        // If an error is returned we should stop iterating on the child statements and return the error.
        let should_continue = (closure)(self)?;

        // If the closure signals that it does not want to continue stop walking the statements.
        if !should_continue {
            return Ok(());
        }

        // Consume the next child statement
        match &mut self.inner {
            StatementVariant::NewVariable { variable_value, .. } => {
                variable_value.map_mut_child_statements(closure)?;
            },
            StatementVariant::ArrayReference {
                variable_reference, ..
            } => {
                variable_reference.map_mut_child_statements(closure)?;
            },
            StatementVariant::FieldAccess {
                variable_reference,
                field_name: _,
            } => {
                variable_reference.map_mut_child_statements(closure)?;
            },
            StatementVariant::TypeCast(spanned, _) => {
                spanned.map_mut_child_statements(closure)?;
            },
            StatementVariant::MathematicalExpression { lhs, rhs, .. } => {
                lhs.map_mut_child_statements(closure)?;
                rhs.map_mut_child_statements(closure)?;
            },
            StatementVariant::NegateValue(spanned) => {
                spanned.map_mut_child_statements(closure)?;
            },
            StatementVariant::FunctionCall(FunctionCall {
                identifier,
                arguments,
            }) => {
                identifier.map_mut_child_statements(closure)?;

                for (_arg_ident, argument) in arguments.iter_mut() {
                    argument.map_mut_child_statements(closure)?;
                }
            },
            StatementVariant::SetValue { receiver, value } => {
                receiver.map_mut_child_statements(closure)?;
                value.map_mut_child_statements(closure)?;
            },
            StatementVariant::ModifyValueArithmetic {
                receiver,
                symbol: _,
                value,
            } => {
                receiver.map_mut_child_statements(closure)?;
                value.map_mut_child_statements(closure)?;
            },
            StatementVariant::ReturnValue { value } => {
                if let Some(val) = &mut **value {
                    val.map_mut_child_statements(closure)?;
                }
            },
            StatementVariant::Comparison { lhs, ord: _, rhs } => {
                lhs.map_mut_child_statements(closure)?;
                rhs.map_mut_child_statements(closure)?;
            },
            StatementVariant::LogicalOperation { lhs, op: _, rhs } => {
                lhs.map_mut_child_statements(closure)?;
                rhs.map_mut_child_statements(closure)?;
            },
            StatementVariant::If(if_statement) => {
                if_statement.condition.map_mut_child_statements(closure)?;

                for stmt in &mut if_statement.true_branch.body {
                    stmt.map_mut_child_statements(closure)?;
                }

                if let Some(false_branch) = &mut if_statement.false_branch {
                    for stmt in &mut false_branch.body {
                        stmt.map_mut_child_statements(closure)?;
                    }
                }
            },
            StatementVariant::CodeBlock(statement_variants) => {
                for stmt in statement_variants {
                    stmt.map_mut_child_statements(closure)?;
                }
            },
            StatementVariant::Grouping { inner_expr } => {
                inner_expr.map_mut_child_statements(closure)?;
            },
            StatementVariant::Loop(spanneds) => {
                for stmt in spanneds {
                    stmt.map_mut_child_statements(closure)?;
                }
            },
            StatementVariant::ArrayInitialization { values } => {
                for stmt in values {
                    stmt.map_mut_child_statements(closure)?;
                }
            },
            StatementVariant::GetPointerTo(spanned) => {
                spanned.map_mut_child_statements(closure)?;
            },
            StatementVariant::DerefPointer(spanned) => {
                spanned.map_mut_child_statements(closure)?;
            },
            StatementVariant::While {
                condition,
                body: branch,
            } => {
                condition.map_mut_child_statements(closure)?;

                for stmt in &mut branch.body {
                    stmt.map_mut_child_statements(closure)?;
                }
            },

            // Nowhere to traverse to
            StatementVariant::InternalCheckedReference { .. }
            | StatementVariant::BasicReference { .. }
            | StatementVariant::Value(_)
            | StatementVariant::ControlFlow(_) => (),
        }

        Ok(())
    }
}

#[derive(Display, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ItemVisibility
{
    /// Not available to any scopes besides the file it was created in
    #[default]
    Private, // priv
    /// Is exposed as a function to import
    Public, // pub
    /// Branches are parsed like function, and this type is supposed to indicate that the function is actually a branch.
    /// A branch does not have any visibility, it is only for debugging.
    Branch,
}

#[derive(Debug, Clone)]
pub struct GlobalContext
{
    /// Contains all of the function definitions created in the whole project, including functions present in the dependencies.
    /// `PATH` contains the full access path to the function including the name of the function.
    /// `NAME` contains the plain name of the function.
    pub function_definitions: PathMap<Vec<String>, String, FunctionDefinition>,

    /// Contains all of the function signatures created in the whole project, including functions present in the dependencies.
    /// `PATH` contains the full access path to the function including the name of the function.
    /// `NAME` contains the plain name of the function.
    /// **ENSURE** That a function exists in both the map of signatures and definitions.
    pub function_signatures: PathMap<Vec<String>, String, FunctionSignature>,

    /// Contains all of the items created in the whole project, including items present in the dependencies.
    /// `PATH` contains the full access path to the item including the name of the item.
    /// `NAME` contains the plain name of the item. Two different items cannot share the same name, thus the same `PATH`.
    /// By default a item's context can be fetched via removing the item name from the given item's key. This is important when trying to resolve imports from a given item.
    pub items: PathMap<Vec<String>, String, CustomItem>,

    /// A map of all parsed files' path and their name.
    pub parsed_files: HashMap<Vec<String>, PathBuf>,

    /// External declerations present in each context file.
    /// The reason why these external decls still have a path is to check the scope validity.
    /// It so that a different context cannot reference an ffi decl from an other file.
    pub external_declerations: PathMap<Vec<String>, String, ExternalDeclerationType>,

    /// These are all the imports belonging to one [`Context`] instance.
    pub ctx_imports: HashMap<Vec<String>, HashMap<String, ImportType>>,

    /// Name of the global context.
    /// This is only for displaying the name of the context, this shouldnt be used in anything critical.
    pub name: String,
}

impl GlobalContext
{
    pub fn new(name: String) -> Self
    {
        Self {
            name,
            function_signatures: PathMap::new(),
            function_definitions: PathMap::new(),
            items: PathMap::new(),
            external_declerations: PathMap::new(),
            parsed_files: HashMap::new(),
            ctx_imports: HashMap::new(),
        }
    }

    pub fn append_ctx(&mut self, ctx: &Context)
    {
        // Store the context's functions
        for (path, name, (def, sig)) in ctx.functions.iter() {
            self.function_definitions
                .insert(path.clone(), name.clone(), def.clone());

            self.function_signatures
                .insert(path.clone(), name.clone(), sig.clone());
        }

        // Store the context's items
        for (path, name, def) in ctx.items.iter() {
            self.items.insert(path.clone(), name.clone(), def.clone());
        }

        // Store ffi decls with their path aswell
        for (name, decl) in ctx.ffi_declerations.iter() {
            self.external_declerations
                .insert(ctx.path.clone(), name.clone(), decl.clone());
        }

        // Store imports from context file
        self.ctx_imports
            .insert(ctx.path.clone(), ctx.imports.clone());
    }

    pub fn append_global_ctx(&mut self, g_ctx: GlobalContext) -> anyhow::Result<()>
    {
        // Store the context's functions
        for (path, name, def) in g_ctx.function_definitions.iter() {
            if let Some(_) =
                self.function_definitions
                    .insert(path.clone(), name.clone(), def.clone())
            {
                return Err(ParserError::ContextItemCollision(
                    (*path).clone(),
                    g_ctx.name.clone(),
                    self.name.clone(),
                )
                .into());
            }
        }

        for (path, name, sig) in g_ctx.function_signatures.iter() {
            if let Some(_) =
                self.function_signatures
                    .insert(path.clone(), name.clone(), sig.clone())
            {
                return Err(ParserError::ContextItemCollision(
                    (*path).clone(),
                    g_ctx.name.clone(),
                    self.name.clone(),
                )
                .into());
            }
        }

        // Store the context's items
        for (path, name, def) in g_ctx.items.iter() {
            if let Some(_) = self.items.insert(path.clone(), name.clone(), def.clone()) {
                return Err(ParserError::ContextItemCollision(
                    (*path).clone(),
                    g_ctx.name.clone(),
                    self.name.clone(),
                )
                .into());
            }
        }

        // Store ffi decls with their path aswell
        for (path, name, decl) in g_ctx.external_declerations.iter() {
            if let Some(_) =
                self.external_declerations
                    .insert(path.clone(), name.clone(), decl.clone())
            {
                return Err(ParserError::ContextItemCollision(
                    (*path).clone(),
                    g_ctx.name.clone(),
                    self.name.clone(),
                )
                .into());
            }
        }

        // Store imports from context file
        self.ctx_imports.extend(g_ctx.ctx_imports);

        self.parsed_files.extend(g_ctx.parsed_files);

        Ok(())
    }
}

/// A [`Context`] instance represents one source file.
/// The instance has its own imports and external declerations (`extern`). These cannot be imported by other contexts.
/// If however a file is imported, then the imported file's items are stored in the [`GlobalContext`].
/// The simplest way to explain a context is basically a type representing a source file.
#[derive(Clone, Debug)]
pub struct Context
{
    /// This field stores all the functions created for this context.
    /// `PATH` contains the full access path to the function including the name of the function.
    /// `NAME` contains the plain name of the function.
    pub functions: PathMap<Vec<String>, String, (FunctionDefinition, FunctionSignature)>,

    /// This field stores all the items created for this context.
    /// `PATH` contains the full access path to the item including the name of the item.
    /// `NAME` contains the plain name of the item. Two different items cannot share the same name, thus the same `PATH`.
    pub items: PathMap<Vec<String>, String, CustomItem>,

    /// Imports defined in the source code. These can be either source code imports or dependency imports.
    /// The actual imported function or file is the key in this map.
    pub imports: HashMap<String, ImportType>,

    /// FFI declerations are raw ffi function definitions, which are valid when the right object files are linked with the project. (such as libc when linking with clang)
    /// FFI declarations cannot be imported from other crates, contexts.
    pub ffi_declerations: HashMap<String, ExternalDeclerationType>,

    /// Path to the source file this context represents.
    /// This is used to create an access path to a context's items.
    /// This is not checked when checking for circular dependencies (when two files import eachother or two dependencies depend on eachother).
    pub path: Vec<String>,
}

impl Context
{
    pub fn new(path: Vec<String>) -> Self
    {
        Self {
            functions: PathMap::new(),
            items: PathMap::new(),
            imports: HashMap::new(),
            ffi_declerations: HashMap::new(),
            path,
        }
    }

    pub fn create_function(
        &self,
        vis: ItemVisibility,
        name: String,
        path: Vec<String>,
        arguments: FunctionArguments,
        return_type: Type,
        compiler_instructions: OrdSet<CompilerInstruction>,
        body: Vec<Spanned<StatementVariant>>,
        enabling_features: OrdSet<String>,
        span: SpanInfo,
        external_decleration: bool,
    ) -> (FunctionDefinition, FunctionSignature)
    {
        (
            FunctionDefinition {
                compiler_instructions,
                enabling_features,
                body,
                span,
            },
            FunctionSignature {
                visibility: vis,
                name,
                path,
                args: arguments,
                return_type,
                external_decleration,
            },
        )
    }

    pub fn create_struct(
        &self,
        vis: ItemVisibility,
        name: String,
        fields: OrdMap<String, Type>,
        generics: OrdMap<String, OrdSet<String>>,
        attributes: StructAttributes,
    ) -> StructDefinition
    {
        StructDefinition {
            visibility: vis,
            name,
            fields,
            generics,
            attributes,
        }
    }
}

pub fn find_closing_paren<S: Streamable<Spanned<Token>>>(tokens: &S) -> Option<usize>
{
    tokens.peek_remainder().and_then(|tkns| {
        let mut parentheses_counter: usize = 1;

        for (idx, token) in tkns.iter().enumerate() {
            if token.get_inner() == &Token::OpenParentheses {
                parentheses_counter += 1;
            }
            else if token.get_inner() == &Token::CloseParentheses {
                parentheses_counter -= 1;
            }

            if parentheses_counter == 0 {
                return Some(idx);
            }
        }

        None
    })
}

/// This function will return the idx of the earliest occurence of a `|` in the provided slice.
pub fn find_next_bitor(bitor_start_slice: &[Token]) -> Result<usize>
{
    let iter = bitor_start_slice.iter().enumerate();

    for (idx, token) in iter {
        match token {
            Token::BitOr => return Ok(idx),
            _ => continue,
        }
    }

    Err(ParserError::SyntaxError(SyntaxError::LeftOpenParentheses).into())
}

pub fn find_closing_braces<S: Streamable<Spanned<Token>>>(tokens: &S) -> Option<usize>
{
    tokens.peek_remainder().and_then(|tkns| {
        let mut braces_counter: usize = 1;

        for (idx, token) in tkns.iter().enumerate() {
            if token.get_inner() == &Token::OpenBraces {
                braces_counter += 1;
            }
            else if token.get_inner() == &Token::CloseBraces {
                braces_counter -= 1;
            }

            if braces_counter == 0 {
                return Some(idx);
            }
        }

        None
    })
}

pub fn find_closing_comma(slice: &[Token]) -> Result<usize>
{
    let mut paren_level = 0;

    for (idx, item) in slice.iter().enumerate() {
        if *item == Token::OpenParentheses {
            paren_level += 1;
        }
        else if *item == Token::CloseParentheses {
            paren_level -= 1;
        }

        if *item == Token::Comma && paren_level == 0 || slice.len() - 1 == idx {
            return Ok(idx);
        }
    }

    Err(ParserError::InvalidFunctionCallArguments.into())
}

pub fn find_next_comma(slice: &[Token]) -> Result<usize>
{
    for (idx, item) in slice.iter().enumerate() {
        if *item == Token::Comma {
            return Ok(idx);
        }
    }

    Err(ParserError::SyntaxError(SyntaxError::CommaNotFound).into())
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Hash)]
pub struct StructAttributes
{
    /// Compiler instructions given as attributes to the struct.
    compiler_instructions: OrdSet<CompilerInstruction>,

    /// The Set should consist of the full access path to the traits implemented.
    /// Example: {["dep1", "common", "trait1"], ["dep1", "common", "trait2"]}
    pub traits_implemented: OrdSet<Vec<String>>,

    /// This field contains all the functions implemented for the struct.
    /// The function can be implemented through a trait or just normal impl statements.
    pub impl_fn_list: OrdMap<String, (FunctionSignature, FunctionDefinition)>,
}

impl StructAttributes
{
    pub fn new(
        compiler_instructions: OrdSet<CompilerInstruction>,
        traits_implemented: OrdSet<Vec<String>>,
        impl_fn_list: OrdMap<String, (FunctionSignature, FunctionDefinition)>,
    ) -> Self
    {
        Self {
            compiler_instructions,
            traits_implemented,
            impl_fn_list,
        }
    }
}

/// Function implementation variant for a struct.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ImplType
{
    /// Trait implementations should contain the whole access path to the trait function.
    TraitImplementation(Vec<String>),

    /// A struct implementation only consist of a function name since its access path doesnt matter.
    /// I am not planning to make functions implemented for a function accessible outside of the struct's variable. ( ie. no ```Struct::function1()``` )
    StructImplementation(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, strum::EnumTryAs)]
pub enum ParsedState<PARSED, UNPARSED>
{
    Parsed(PARSED),
    Unparsed(UNPARSED),
}

#[derive(PartialEq, Eq, Debug, Clone, Hash)]
pub struct StructDefinition
{
    pub visibility: ItemVisibility,
    pub name: String,
    pub fields: OrdMap<String, Type>,
    pub generics: OrdMap<String, OrdSet<String>>,
    pub attributes: StructAttributes,
}

/// All of the custom types implemented by the User are defined here
#[derive(Debug, Clone, PartialEq, Display, Hash, Eq)]
pub enum CustomItem
{
    Struct(StructDefinition),
    Enum
    {
        name: String,
        // Enum type
        ty: Type,
        // Enum variant values
        variants: OrdMap<String, Spanned<StatementVariant>>,
    },
    Trait
    {
        name: String,
        functions: OrdMap<String, FunctionSignature>,
        access_path: Vec<String>,
    },
}

#[derive(Debug, Clone, Display, PartialEq, Eq, Hash)]
pub enum DerefMode
{
    Value,
    Address,
}

/// The representation of an if statement. When else if statements are chained they go into the false branch.
/// Example:
/// ```fog
/// if (a) {
///     # a stuff
/// }
/// else if (b) {
///     # b stuff
/// }
/// else {
///     # else stuff
/// }
/// ```
/// Is interpreted as:
/// ```
/// If {
///     true: # a stuff
///     false: If {
///         true: # b stuff
///         false: # else stuff
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct If
{
    pub condition: Box<Spanned<StatementVariant>>,

    pub true_branch: Branch,
    pub false_branch: Option<Branch>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Branch
{
    pub body: Vec<Spanned<StatementVariant>>,
    pub span: SpanInfo,
}

#[derive(Debug, Copy, Clone, Display, PartialEq, Eq, Hash)]
pub enum Order
{
    Equal,
    NotEqual,
    Bigger,
    EqBigger,
    Smaller,
    EqSmaller,
}

#[derive(Debug, Copy, Clone, Display, strum_macros::EnumTryAs, PartialEq, Eq, Hash)]
pub enum LogicalOperator
{
    And,
    Xor,
    Or,
}

impl Order
{
    pub fn into_int_predicate(&self, signed: bool) -> IntPredicate
    {
        if signed {
            match self {
                Order::Equal => IntPredicate::EQ,
                Order::NotEqual => IntPredicate::NE,
                Order::Bigger => IntPredicate::SGT,
                Order::EqBigger => IntPredicate::SGE,
                Order::Smaller => IntPredicate::SLT,
                Order::EqSmaller => IntPredicate::SLE,
            }
        }
        else {
            match self {
                Order::Equal => IntPredicate::EQ,
                Order::NotEqual => IntPredicate::NE,
                Order::Bigger => IntPredicate::UGT,
                Order::EqBigger => IntPredicate::UGE,
                Order::Smaller => IntPredicate::ULT,
                Order::EqSmaller => IntPredicate::ULE,
            }
        }
    }

    pub fn into_float_predicate(&self) -> FloatPredicate
    {
        match self {
            Order::Equal => FloatPredicate::OEQ,
            Order::NotEqual => FloatPredicate::ONE,
            Order::Bigger => FloatPredicate::OGT,
            Order::EqBigger => FloatPredicate::OGE,
            Order::Smaller => FloatPredicate::OLT,
            Order::EqSmaller => FloatPredicate::OLE,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Hash)]
pub struct UnparsedFunctionDefinition
{
    pub signature: FunctionSignature,
    pub inner: Vec<Token>,

    /// This is used to offset the index when fetching [`DebugInformation`] about [`ParsedToken`]s inside the function.
    pub token_offset: usize,
}

#[derive(Debug, Clone, PartialEq, Hash, Default, Eq)]
pub struct FunctionDefinition
{
    /// The actual body of the function.
    pub body: Vec<Spanned<StatementVariant>>,

    /// Compiler instructions for this specific function.
    pub compiler_instructions: OrdSet<CompilerInstruction>,

    /// Features required to be enabled for this function.
    pub enabling_features: OrdSet<String>,

    pub span: SpanInfo,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct FunctionSignature
{
    /// Name of the function.
    pub name: String,
    /// Path for the function.
    pub path: Vec<String>,
    /// Required arguments of the function.
    pub args: FunctionArguments,
    /// Return type of the function.
    pub return_type: Type,
    /// The visibility of this function in the given [`Context`] (scope).
    pub visibility: ItemVisibility,
    /// It sets whether this is an external decleration. If this is one then the function is called as is, no path is appended at codegen to the call.
    pub external_decleration: bool,
}

impl FunctionSignature
{
    pub fn callable_name(&self, is_main: bool) -> String
    {
        if is_main {
            return String::from("main");
        }

        if self.external_decleration {
            self.name.clone()
        }
        else {
            self.path.join("::").add(&format!("::{}", self.name))
        }
    }
}

impl std::fmt::Display for FunctionSignature
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        f.write_str(&format!("[Function Signature]:\n{:#?}", self))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct FunctionArguments
{
    /// Even though [`UniqueId`]s are truly unique, we still dont want to use them (for now) as a key because strings are unique in this context.
    pub arguments: OrdMap<String, (Type, UniqueId)>,
    /// Made for backwards compatibility with FFI functions. (`...`)
    pub ellipsis_present: bool,
    /// The map consists of the generic types and their traits.
    /// ie: { "T": {"trait1", "trait2"} }
    /// Functions containing generics are generated when a function call is made to the specific function.
    /// Basically, when a function with generics is called, it will check the arguments and if the arguments have the traits needed it will create a new function instance which will have the concrete types as its arguments.
    pub generics: OrdMap<String, OrdSet<String>>,
    /// If the function is being implemented for a valid type, this field will contain the type we are implementing for.
    pub referenced_receiver: Option<Type>,
}

impl FunctionArguments
{
    pub fn new() -> Self
    {
        Self {
            arguments: OrdMap::new(),
            generics: OrdMap::new(),
            ellipsis_present: false,
            referenced_receiver: None,
        }
    }

    /// We need to implement a Custom eq check on [`FunctionArguments`]s because the use of the [`UniqueId`] they both contain.
    /// If the argument's order and name match this returns `true` otherwise `false`.
    pub fn check_arg_eq(&self, rhs: &Self) -> bool
    {
        self.arguments
            .iter()
            .map(|(name, (ty, _))| (name, ty))
            .collect::<Vec<_>>()
            == rhs
                .arguments
                .iter()
                .map(|(name, (ty, _))| (name, ty))
                .collect::<Vec<_>>()
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum FunctionArgumentIdentifier<IDENT, IDX>
{
    Identifier(IDENT),
    Order(IDX),
}

pub fn fn_arg_to_string(fn_name: &str, fn_arg: &FunctionArgumentIdentifier<String, usize>)
-> String
{
    match fn_arg {
        FunctionArgumentIdentifier::Identifier(ident) => ident.to_string(),
        FunctionArgumentIdentifier::Order(idx) => {
            format!("{fn_name}_idx_{idx}_arg")
        },
    }
}

#[derive(
    Debug, Clone, PartialEq, strum_macros::Display, Eq, Hash, EnumDiscriminants, EnumTryAs,
)]
#[strum_discriminants(derive(Hash))]
pub enum CompilerInstruction
{
    /// See llvm function attributes
    Cold,
    NoFree,
    Inline,
    NoUnWind,

    /// Feature flag to only enable compilation of the function if a certain function is enabled
    Feature(String),
}

impl CompilerInstruction
{
    pub fn into_llvm_attribute(
        &self,
        context: &inkwell::context::Context,
    ) -> anyhow::Result<Attribute>
    {
        Ok(match self {
            CompilerInstruction::Cold => {
                context.create_enum_attribute(Attribute::get_named_enum_kind_id("cold"), 0)
            },
            CompilerInstruction::NoFree => {
                context.create_enum_attribute(Attribute::get_named_enum_kind_id("nofree"), 0)
            },
            CompilerInstruction::Inline => {
                context.create_enum_attribute(Attribute::get_named_enum_kind_id("inline"), 0)
            },
            CompilerInstruction::NoUnWind => {
                context.create_enum_attribute(Attribute::get_named_enum_kind_id("nounwind"), 0)
            },
            CompilerInstruction::Feature(_) => {
                return Err(
                    CodeGenError::InternalFunctionCompilerHintParsingError(self.clone()).into(),
                );
            },
        })
    }
}

impl From<CompilerInstructionDiscriminants> for CompilerInstruction
{
    fn from(val: CompilerInstructionDiscriminants) -> Self
    {
        match val {
            CompilerInstructionDiscriminants::Cold => CompilerInstruction::Cold,
            CompilerInstructionDiscriminants::NoFree => CompilerInstruction::NoFree,
            CompilerInstructionDiscriminants::Inline => CompilerInstruction::Inline,
            CompilerInstructionDiscriminants::NoUnWind => CompilerInstruction::NoUnWind,
            CompilerInstructionDiscriminants::Feature => {
                CompilerInstruction::Feature(String::new())
            },
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum MathematicalSymbol
{
    Addition,
    Subtraction,
    Division,
    Multiplication,
    Modulo,
    Power,
}

///
/// Bits	Signed	Unsigned	Float
/// 8-bit	-	    uintsmall	-
/// 16-bit	inthalf	uinthalf	floathalf
/// 32-bit	int	    uint	    float
/// 64-bit	intlong	uintlong	floatlong
///
/// Numeric suffixes will also be supported
/// The list of suffixes are found here:
///

// The list of the numeric suffiexes
pub const NUMERIC_SUFFIX: &[(&str, TypeDiscriminants)] = &[
    ("uintsmall", TypeDiscriminants::U8),
    ("uinthalf", TypeDiscriminants::U16),
    ("uint", TypeDiscriminants::U32),
    ("uintlong", TypeDiscriminants::U64),
    ("inthalf", TypeDiscriminants::I16),
    ("int", TypeDiscriminants::I32),
    ("intlong", TypeDiscriminants::I64),
    ("floathalf", TypeDiscriminants::F16),
    ("float", TypeDiscriminants::F32),
    ("floatlong", TypeDiscriminants::F64),
];

#[derive(Debug, Clone, Display, PartialEq, Eq, Hash)]
pub enum ControlFlowType
{
    Break,
    Continue,
}

pub type UniqueId = usize;

/// Wrapper (around [`AtomicUsize`]) [`IdSource`] type.
/// [`AtomicUsize`] with a simplified function interface.
#[derive(Debug)]
pub struct IdSource
{
    inner: AtomicUsize,
}

impl IdSource
{
    /// Creates a new [`IdSource`] with a starting id.
    pub const fn new(starting_id: usize) -> Self
    {
        Self {
            inner: AtomicUsize::new(starting_id),
        }
    }

    /// Fetches current [`AtomicUsize`] state and increments it by one.
    pub fn get_unique_id(&self) -> UniqueId
    {
        self.inner
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    /// Sets the current internal state of the [`IDSource`].
    pub fn set_current_unique_id(&self, id: UniqueId)
    {
        self.inner.store(id, std::sync::atomic::Ordering::Relaxed);
    }

    /// Fetches the current state of the internal [`AtomicUsize`].
    pub fn get_current_id(&self) -> usize
    {
        self.inner.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// This static is a Variable Id source. This means that all of the variables (function argmuents included) have a unique id generated by this function.
/// This is crucial when implementing a pre allocation table for loops
pub static VARIABLE_ID_SOURCE: IdSource = IdSource::new(0);

#[derive(Debug, Clone, Display, PartialEq, Eq, Hash, strum_macros::EnumTryAs)]
/// VariableReferences are the lowest layer of referencing a variable. This enum wrapped in a ParsedToken, consult the documentation of that enum variant for more information.
/// VariableReferences should not contain themselves as they are only for referencing a variable, there is not much more to it.
pub enum VariableReference
{
    /// Variable name and custom identifier number (id for global scope)
    BasicReference
    {
        /// The referred variable's name
        variable_name: String,
        // The referred variables global id
        // id: usize
    },
    ///
    StructField
    {
        /// Inner reference for the underlying variable
        inner_reference: Box<Spanned<VariableReference>>,
        /// The field name we are trying to access
        field_name: String,
    },
    ArrayIndex
    {
        /// Inner reference for the underlying variable
        inner_reference: Box<Spanned<VariableReference>>,
        /// The index we are trying to access through the variable
        index: Box<Spanned<StatementVariant>>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StructFieldRef
{
    /// Variable reference enum this shows the underlying variable its referring from
    pub variable_ref: Box<VariableReference>,
    /// This field is for verifying types (Even if the struct fields match it could still be two different structs)
    pub struct_name: String,
    /// The actual struct body, this contains the fields paired with their types. (In order of insertion)
    /// This field uses an [`OrdMap`] so that [`Hash`] can be implemented.
    pub struct_fields: OrdMap<String, Type>,
    /// This is the fields name we are refering
    pub field: StructFieldType<
        String,
        (
            FunctionSignature,
            OrdMap<
                FunctionArgumentIdentifier<String, usize>,
                (Spanned<StatementVariant>, (Type, UniqueId)),
            >,
        ),
    >,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StructFieldType<F, FN>
{
    Field(F),
    Function(FN),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArrayIndexing
{
    pub variable_reference: Box<VariableReference>,
    pub idx: Box<Spanned<StatementVariant>>,
}

/// The first item of the StructFieldReference is used to look up the name of the variable which stores the Struct.
/// The functions which take the iterator of the `field_stack` field should not be passed the first item of the iterator, since the first item is used to look up the name of the variable which stores the struct.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StructFieldReference
{
    /// The name of the fields which get referenced
    pub field_stack: Vec<String>,
}

impl Default for StructFieldReference
{
    fn default() -> Self
    {
        Self::new()
    }
}

impl StructFieldReference
{
    /// Creates an instnace from a single entry
    pub fn from_single_entry(field_name: String) -> Self
    {
        Self {
            field_stack: vec![field_name],
        }
    }

    /// Initializes an instance from a list of field entries
    pub fn from_stack(field_stack: Vec<String>) -> Self
    {
        Self { field_stack }
    }

    /// Creates an instnace from an empty list
    pub fn new() -> Self
    {
        Self {
            // Most struct references are one field deep, might aswell take a guess
            field_stack: Vec::with_capacity(1),
        }
    }
}

pub type TypeMap = PathMap<Vec<String>, String, CustomItem>;
pub type FnSigMap = PathMap<Vec<String>, String, FunctionSignature>;
pub type ExternalDeclMap = PathMap<Vec<String>, String, ExternalDeclerationType>;
pub type ImportMap = HashMap<String, ImportType>;
pub type VariableMap<V: VariableInformation> = HashMap<String, V>;

/// An identifier map is only valid for a scope. It does not contain the global list of identifiers.
pub struct IdentifierMap<'a, V: VariableInformation>
{
    pub items: &'a TypeMap,
    pub function_sigs: &'a FnSigMap,
    pub external_declerations: &'a ExternalDeclMap,
    pub imports: Option<&'a ImportMap>,
    pub variable_map: &'a mut VariableMap<V>,
    pub path: &'a Vec<String>,
}

/// A common interface for all variable storing types.
pub trait VariableInformation
{
    fn get_type(&self) -> &Type;
}

impl VariableInformation for Box<Type>
{
    fn get_type(&self) -> &Type
    {
        &self
    }
}
