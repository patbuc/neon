# Neon Reference

The language, its standard library, the REPL, and the benchmarks. For building and running Neon, see the
[README](../README.md).

- [Language Features](#language-features)
- [Code Examples](#code-examples)
- [Standard Library](#standard-library)
- [Using the REPL](#using-the-repl)
- [Benchmarks](#benchmarks)

## Language Features

### Data Types

**Primitives:**
- **Numbers** - An integer literal (decimal, or `0xFF` hex, `0b101` binary, `0o17` octal) with no `.` and
  no exponent is a 64-bit int; a literal with a `.` or exponent (`3.14`, `1.5e-3`, `2E+2`) is a 64-bit
  float. An int literal that doesn't fit in `i64` is a compile error.
- **Booleans** - `true` and `false`
- **Strings** - Unicode text with escapes (e.g., `"hello"`, `"world\n"`)
- **Nil** - Null value represented as `nil`

**Collections:**
- **Arrays** - Ordered, mutable, indexed collections (e.g., `[1, 2, 3]`)
- **Maps** - Key-value dictionaries (e.g., `{"name": "Alice", "age": 30}`). A key can be a string,
  number, boolean, enum variant, array, or struct instance.
- **Sets** - Unique value collections (e.g., `#{1, 2, 3}`)

**Other Types:**
- **Ranges** - Immutable, lazy sequences of integers: exclusive `1..10` or inclusive `1..=10`. In an index either bound may be omitted: `a[1..]` runs to the end, `a[..2]` starts at 0, `a[..]` is a whole copy (a missing start is 0, a missing end is the size); `..=` still needs its end, and `1..` outside an index is a compile error. Prints as `1..4` / `1..=4`, compares equal by bounds, and indexes like an array (including negative indices) without materializing its elements. Not usable as a map key.
- **Functions** - First-class values
- **Structs** - User-defined data structures

### Variables

```neon
var x = 10        // Mutable variable
val name = "Bob"  // Immutable variable
```

`val`/`var` also destructure a tuple pattern - an Array of exactly the right
length - binding each element to a name; `_` skips a position without
declaring anything. Any other value is a runtime error (`Cannot destructure
number into 2 names`, `Cannot destructure array of size 1 into 2 names`):

```neon
val (a, b) = [1, 2]
print(a, b)  // 1 2

var (x, _, z) = [1, 2, 3]
```

### Statements and Newlines

A newline ends a statement, so two statements can't share a line without one:

```neon
val x = 1 val y = 2
// error[E0005]: expecting '\n' or '\0' after value declaration.
```

An expression continues onto the next line only when the line ends with a
binary operator. A line that instead begins with an operator starts a new
statement, so `+ 2` is a syntax error (`+` isn't a valid statement start)
while `- 2` compiles as its own expression statement (unary negation):

```neon
val x = 1 +
    2
print(x)  // 3
```

A line that begins with `.` or `?.` (but not `..`/`..=`) is the exception: it
continues the previous statement as a method chain. A blank line or a
comment line in between still ends the statement.

```neon
val r = [1, 2, 3, 4]
    .slice(0, 2)
    .join(",")
print(r)  // 1,2
```

Forms from other languages are compile errors (`E0063`) whose message names the Neon form: `let` and `const`
(use `val` or `var`), `class` (use `struct` and `impl`), a trailing `i++` or `i--` (use `+= 1` or `-= 1`), `;`,
`=>` (write `fn(x) { ... }` or a trailing block), and a C-style `for` (use `for i in 0..n { }`). `let`, `const`
and `class` are ordinary identifiers; the hint fires only at the start of a statement when another identifier
follows on the same line.

### Functions

```neon
fn add(a, b) {
    a + b
}

fn greet(name) {
    print("Hello, ${name}!")
}

fn fibonacci(n) {
    if n <= 1 {
        return n
    }
    return fibonacci(n - 1) + fibonacci(n - 2)
}
```

A function's last expression statement is its return value — no `return`
needed. Any other kind of last statement (like `greet`'s `print`, above)
returns `nil`, and so does a bare `return`. When the whole body is one
expression, a named function or method can skip the braces with `= expr`:

```neon
fn sq(x) = x * x
print(sq(3))  // 9
```

Lambdas can't use `= expr`, but their last expression is still their return
value:

```neon
val inc = fn(x) { x + 1 }
print(inc(4))  // 5
```

Parameters are immutable inside the function body: assigning to one is a
compile error, naming the parameter.

```neon
fn f(x) {
    x = x + 1  // error[E0015]: cannot assign to immutable variable 'x'
    return x
}
```

Functions are first-class values: they can be stored in variables, passed as
arguments, and returned from other functions.

```neon
fn double(x) = x * 2

fn apply(f, value) {
    return f(value)
}

val g = double
print(apply(g, 3))  // 6
```

Functions can be nested, and a nested function closes over the variables of
the functions enclosing it: each call to `counter()` gets its own `n`, and
`inc` keeps reading and writing that same `n` even after `counter()` has
returned.

```neon
fn counter() {
    var n = 0
    fn inc() {
        n = n + 1
        return n
    }
    return inc
}

val c = counter()
print(c())  // 1
print(c())  // 2

val other = counter()
print(other())  // 1, independent of c
```

Anonymous functions (`fn(params) { body }`) can be written directly where a
value is expected, and close over their surroundings just like a named
function.

```neon
fn apply(f, value) {
    return f(value)
}

val double = fn(x) {
    return x * 2
}
print(apply(double, 3))               // 6
print(apply(fn(x) { return x + 1 }, 3))  // 4
```

A statement starting with `fn(` is a lambda expression, not a named function
declaration, so it can be called immediately:

```neon
fn(x) {
    print(x)
}(5)  // 5
```

#### Tail Calls

A call in tail position reuses the caller's frame, so tail recursion isn't limited by the
call-depth limit (1,000,000 frames). Tail position is the operand of `return` and a function's
last expression (including `fn f() = expr`). When an `if`/`else` expression, a `match` or a
ternary is in tail position, so are its branches and arms. Parentheses don't change tail
position. Method calls count too, including a closure stored in a field. Operands of `&&`, `||` and `??` and script-level code are not tail
positions. A tail call to a native function, a struct constructor or a native method behaves
like a call followed by a return. Calls inside a `try` body are never tail calls, so deep
recursion through `return f(...)` there hits the frame limit. Keep the risky call in the `try` and
make the recursive call after it; see [Errors](#errors).

```neon
fn count(n, limit) = n >= limit ? n : count(n + 1, limit)

print(count(0, 2000000))  // 2000000
```

A frame replaced by a tail call is gone, so the stack trace of a runtime error lists only the
frames still live.

#### Trailing Blocks

When a function literal is a call's last (or only) argument, it can be
written as a block right after the call instead of `fn(...) { ... }`. Any
other arguments stay inside the parentheses, and the block takes the
function's place as the last one; a call with no other arguments can drop
the parentheses entirely:

```neon
print([1, 2, 3].map { it * 2 })                   // [2, 4, 6]
print([1, 2, 3].reduce(0) { acc, x -> acc + x })  // 6
twice { print("hi") }
```

Named parameters go in a `name, name ->` header before the body, just like a
lambda's parameter list:

```neon
print(["a", "bb", "ccc"].sortBy { s -> s.size() })
```

A parameter can be a tuple pattern, which destructures that argument like
`val (a, b) = ...` (`_` skips a position; nested patterns are not allowed):

```neon
print([[1, 2]].map { (a, b) -> a + b })  // [3]
print([[1, 2], [3, 4]].reduce(0) { acc, (a, b) -> acc + a * b })  // 14
```

A block with no `->` header takes an implicit parameter named `it`, but only
when its body actually reads or assigns a free `it`; a block that never
mentions `it` takes zero parameters instead, same as `fn() { ... }`:

```neon
print([1, 2, 3].map { it * 2 })   // it is the element
twice { print("hi") }             // no parameters at all
```

A block with no header also accepts more arguments than it declares and drops
the extras, so `(0..3).map { [] }` works. Passing fewer than it declares is
still an arity error, as is any mismatch for a named function, an
`fn(...) { }` literal, or a block with a `->` header.

A block that declares its own `it` — as a parameter or a `val it`/`var it` —
doesn't get the implicit one, and nested blocks each bind their own `it`
independently of any outer one. A `for it in ...` loop variable only exists
inside that loop's body; the block's `it` is unaffected outside it:

```neon
print([[1, 2], [3]].map { it.map { it * 10 } })   // inner it shadows the outer one
```

`return` inside a trailing block returns from the block itself, same as any
other lambda, not from the function the block was passed into.

Trailing blocks aren't allowed in an `if`/`while` condition or a `for ... in`
collection — Neon can't tell the block apart from the statement body that
follows. Parenthesize the call instead:

```neon
if ([1, 2, 3].filter { it > 1 }.isEmpty()) {
    print("empty")
}
```

#### Hoisting

Every top-level `fn`, `struct`, `val`, and `var` is visible throughout the
file. Functions and structs are ready before any statement runs, so a
top-level function can be called above its own declaration, and its body can
name any top-level declaration, including ones that come later:

```neon
print(f())  // 1
fn f() { return 1 }
```

```neon
fn f() { return y }
val y = 2
print(f())  // 2
```

`val`/`var` are initialized when their statement runs, in order. Reading one
from inside a function that gets called too early is a runtime error, naming
the variable and the reading line:

```neon
fn f() { return y }
print(f())
val y = 2
// [1:17] variable 'y' used before initialization
```

At the top level itself, naming a `val`/`var` before its declaration is a
compile error instead:

```neon
print(b)
val b = 1
// error[E0017]: cannot use 'b' before its declaration
```

```neon
val x = x
// error[E0016]: cannot read 'x' in its own initializer
```

The same hoisting applies inside a block or function body: a block's own
`fn` declarations are visible throughout that block, so nested functions can
call each other in any order. Calling one before its `fn` line has run is
the same use-before-initialization error, naming the function:

```neon
fn outer() {
    fn a(n) { return b(n) }
    fn b(n) { return n }
    return a(1)
}
print(outer())  // 1
```

`val`/`var` declared in a block stay ordered: a nested function can't name a
block variable declared after it.

### Generators

A function whose own body contains `yield` is a generator. This holds for named functions, function literals
and `impl` methods. Calling it checks the arguments but runs none of the body; it returns a `Generator`.

```neon
fn count(limit) {
    var i = 0
    while i < limit {
        yield i
        i += 1
    }
    return "done"
}

val g = count(2)
print(g.next())    // 0
print(g.next())    // 1
print(g.next())    // done
print(g.isDone())  // true

for x in count(3) {
    print(x)       // 0, 1, 2
}
```

- `next()` runs the body to the next `yield` and returns the yielded value. When the body ends, `next()`
  returns its `return` value (`nil` if there is none) and the generator is done.
- `yield` is an expression whose value is always `nil`. Its operand is optional, and like `return` it ends
  at the newline: a bare `yield` yields `nil`.
- A `yield` inside a nested function belongs to that function, not the enclosing one.
- Calling `next()` on a finished generator, or on one that is already running, is a runtime error.
- An error thrown inside the body reaches the caller of `next()` and finishes the generator. A `yield`
  inside `try` works, and closures over the generator's locals stay valid between calls.
- `yield` outside any function is a compile error (E0060).
- `impl Generator { ... }` adds methods to every generator, like `impl` on other builtin types.
- A generator prints as `<generator>`.
- `for x in gen` resumes the generator once per element and binds only yielded values; the `return` value is
  dropped. `break` leaves the generator suspended, and a finished generator iterates zero times.

### Control Flow

**If/Else:**

```neon
if x > 10 {
    print("Greater than 10")
} else if x > 5 {
    print("Greater than 5")
} else {
    print("5 or less")
}
```

`if`/`else` is also an expression: its value is the branch's last expression
statement, or `nil` if the branch's last statement isn't an expression. In
expression position `else` is required — a missing one is a compile error
(`if expression requires else`):

```neon
val n = 5
val label = if n > 0 {
    "pos"
} else if n < 0 {
    "neg"
} else {
    "zero"
}
print(label)  // pos
```

For a one-liner, the ternary (`c ? a : b`) is still the shorter choice.

A branch ending in an `if`/`else` *statement* yields `nil`, the same as any
other non-expression last statement — the parser can't tell it apart from a
nested if-expression. Bind it to a `val` first and use that instead:

```neon
val n = 5
val label = if n > 0 {
    val sign = if n > 100 { "big" } else { "small" }
    sign
} else {
    "non-positive"
}
print(label)  // small
```

**While Loops:**

```neon
var i = 0
while i < 5 {
    print(i)
    i = i + 1
}
```

**For Loops:**

```neon
// For-in loop over a range
for i in 0..10 {
    print(i)
}

// For-in loop over arrays
for item in [1, 2, 3, 4, 5] {
    print(item)
}

// For-in loop over ranges
for i in 1..=10 {
    print(i)
}

// For-in loop over map keys
val person = {"name": "Alice", "age": 30}
for key in person {
    print("${key}: ${person[key]}")
}

// For-in loop over map entries, destructuring each [key, value] pair
for (key, value) in person {
    print("${key}: ${value}")
}

// For-in loop over set (order is unspecified)
val numbers = #{1, 2, 3}
for num in numbers {
    print(num)
}
```

`for-in` also destructures a tuple pattern, the same as `val`/`var`: each
element (or, over a Map, each `[key, value]` pair) is bound by position, and
`_` skips a position without declaring anything.

`for-in` gives every iteration its own binding of the loop variable (or
variables), so a closure created in the body keeps that iteration's value.

**Match:**

```neon
enum Color {
    Red
    Green
    Blue
}

fn status(code) {
    return match code {
        200 -> "ok"
        301, 302 -> "moved"
        400..500 -> "client error"
        _ -> "other"
    }
}

print(status(302))  // moved
print(status(404))  // client error
print(status("x"))  // other

val name = match Color.Green {
    Color.Red -> "red"
    Color.Green -> {
        print("checking green")
        "green"
    }
    Color.Blue -> "blue"
}
print(name)  // green

enum Shape {
    Circle(radius)
    Rect(w, h)
}

fn area(s) {
    return match s {
        Shape.Circle(r) -> r * r * 3
        Shape.Rect(w, 0) -> 0
        Shape.Rect(w, h) -> w * h
    }
}
print(area(Shape.Rect(2, 5)))  // 10

val size = match 42 {
    n if n < 10 -> "small"
    n -> "big " + n.toString()
}
print(size)  // big 42
```

`match` is an expression, and also a statement. It tries the arms top to
bottom and runs the first one with a matching pattern; its value is the
arm's value.

- A pattern is a number, string, `true`/`false` or `nil` literal (a leading
  `-` is fine), an `Enum.Variant` or `Enum.Variant(patterns)`, an integer range (`400..500`,
  `1..=5`), `_`, which matches anything, or a bare name, which matches
  anything and binds it (see below). Anything else, such as a call, is a
  compile error (`Invalid match pattern`).
- An arm lists one or more patterns separated by commas and runs if any of
  them matches. A range pattern only matches a number; any other value falls
  through to the next arm.
- A bare name binds the matched value to a new immutable name, visible in
  the arm's guard and body only. It always shadows an outer name of the
  same name. Unguarded, it counts like `_` for coverage. Comma alternatives
  must bind the same names.
- A guard, `pattern if condition -> body`, runs after the pattern matches
  and sees its bindings. If it is false the match falls through to the next
  arm. A guarded arm never counts toward coverage.
- An array pattern, `[1, x, _]`, matches an array of exactly that length;
  its elements are literal, `_`, binding, range, nested array or enum
  variant patterns. One `..` anywhere matches any number of elements, and
  `..rest` binds them to a new array (a copy). A non-array never matches.
  Array patterns never count toward coverage.
- A variant pattern, `Shape.Rect(w, 0)`, matches a payload variant and its
  fields by position against any sub-pattern (literal, `_`, binding, range,
  array or nested variant). The count must equal the variant's field count.
  A payload variant is written with parentheses and a unit variant without,
  and `..` is not allowed inside. Unguarded, a variant pattern whose
  sub-patterns are all bindings or `_` covers its variant; one with a
  refutable sub-pattern covers nothing.
- A module's enum variant is a pattern too: `utils.Color.Red`,
  `u.Shape.Circle(r)`. The enum is identified as written, so `utils.Color`,
  `u.Color` and a local `Color` are different enums in one match.
- An arm's body is an expression, or a `{ ... }` block whose value is its
  last expression statement.
- A match whose patterns include an enum variant is an enum match: every
  other pattern must belong to the same enum, and without a `_` arm every
  variant must be covered.
- A pattern that repeats an earlier one, or comes after `_`, is a compile
  error (`unreachable pattern`).
- If no arm matches, the program stops with a runtime error
  (`No match arm for <value>`).

### Errors

```neon
try {
    val n = parse(input)
    print(n)
} catch (e) {
    print("failed: " + e.message)
}

throw Error("bad input")
throw "any value"
```

- `throw <value>` throws any value. The nearest enclosing `try` runs its `catch (e)` block, and `e` is
  exactly what was thrown. Unwinding crosses function calls and callbacks.
- A runtime error (division by zero, a bad index, a missing file, ...) is catchable too; it arrives as an
  `Error` value whose `message` is the text the uncaught error would show.
- An `Error` records its `line` and `trace()` when it is first thrown or raised, and keeps them when
  rethrown with `throw e`.
- `return`, `break` and `continue` leave a `try` or `catch` block normally. Locals declared in the `try` are
  gone in the `catch`. There is no `finally`.
- Calls inside a `try` body are never tail calls, so deep recursion through `return f(...)` there overflows
  the stack. Keep only the risky call inside the `try`, store its result in a variable, and make the
  recursive call after the `try` statement, where it is a real tail call:

  ```neon
  fn loop(n) {
      var next = nil
      try {
          next = step(n)
      } catch (e) {
          return -1
      }
      if (next == 0) {
          return 0
      }
      return loop(next)
  }
  ```
- An uncaught `Error` ends the program with exit code 70 and reports `[line:col] <message>` plus the
  trace. Any other thrown value reports `Uncaught: <value>` the same way.

### Operators

**Arithmetic:**
- `+` Addition (also string concatenation)
- `-` Subtraction
- `*` Multiplication
- `/` Division (always float, even for two ints)
- `%` Modulo
- `**` Exponentiation
- `-x` Negation (unary)

`+ - * %` on two ints give an int; `**` gives an int for a non-negative int exponent, a float for a
negative one. Any float operand makes the result a float. An int result outside `i64` raises a runtime
error (`integer overflow in <op>`); `%` by zero raises `modulo by zero`. Use `math.div(a, b)` from `std/math`
for integer floor division.

**Comparison:**
- `==` Equal
- `!=` Not equal
- `<` Less than
- `<=` Less than or equal
- `>` Greater than
- `>=` Greater than or equal

Struct instances compare by identity: `==` is true only for the same object, so two instances built with equal
fields are unequal, and `contains`, `indexOf` and `remove` match the same instance only. Arrays, maps, sets,
ranges and enum variants compare structurally; arrays, maps, sets and enum variants compare the instances they
hold by identity.

Ints and floats compare by exact numeric value (`1 == 1.0` is `true`), and an int is the same map key or
set element as an equal integral float.

Arrays order lexicographically under `<`, `<=`, `>` and `>=`: element by element, the first pair that
differs decides, and a prefix is less than the longer array. Nested arrays recurse. Equal elements are
skipped; the first differing pair must be two numbers, two strings or two arrays, else the comparison
error is raised. A NaN in that pair makes all four comparisons false. `min()` and `max()` raise the same
error; `sort()`, `sortBy`, `minBy` and `maxBy` never do (see Array Methods).

**Logical:**
- `&&` Logical AND (short-circuit)
- `||` Logical OR (short-circuit)
- `!` Logical NOT (unary)

**Bitwise:**
- `&` AND, `|` OR, `^` XOR
- `~` NOT (unary)
- `<<` Left shift, `>>` Right shift

Bitwise operators always give an int; a float operand is truncated first.
A shift count outside 0 to 63 is a runtime error (`shift count 64 out of range in <<`).

**Other:**
- `..` Range (exclusive)
- `..=` Range (inclusive)
- `c ? a : b` Ternary
- `a ?? b` Nil coalescing: `a` unless `a` is nil, otherwise `b`. Only `nil` triggers the fallback —
  `false ?? x` is `false`.
- `a?.f`, `a?.m(args)` Optional chaining: nil if `a` is nil (without evaluating the method's
  arguments), otherwise the field or method call. Not assignable.
- `x += e`, `-=`, `*=`, `/=`, `%=`, `**=` Compound assignment

Compound assignment works on variables, fields (`o.n += 1`, `self.n += 1`, `o.inner.n += 1`), and
indexes (`a[i] *= 2`, `m["k"] += 1`), evaluating the target's object/index once. A compound
assignment is an expression whose value is the new value. There is no `++`/`--`; use `+= 1`/`-= 1`.

**Operator Precedence:** `||` has lower precedence than `&&`, so `a || b && c` is evaluated as `a || (b && c)`.
`??` binds looser than `||` but tighter than the ternary, so `a ?? b || c` is `a ?? (b || c)`, and
`c ? a ?? b : d` is `c ? (a ?? b) : d`.

### String Interpolation

```neon
val name = "Alice"
val age = 30
print("Name: ${name}, Age: ${age}")

val x = 5
val y = 10
print("${x} + ${y} = ${x + y}")  // "5 + 10 = 15"
```

The expression inside `${...}` may itself contain strings and braces, e.g. `"${m["k"]}"`.

### Escape Sequences

String literals support `\n`, `\t`, `\r`, `\\`, `\"`, `\$` and `\u{XXXX}` (1 to 6 hex digits).
`\$` keeps `${` from starting an interpolation. Any other escape is a compile error.

```neon
print("say \"hi\"")     // say "hi"
print("a\nb")           // prints two lines
print("\u{1F600}")      // 😀
print("\${name}")       // ${name}
```

### Structs

```neon
struct Point {
    val x
    var y
}

val pt = Point(10, 20)
print(pt.x)  // 10

pt.y = 25    // var fields are mutable
print(pt.y)  // 25
```

Each field is declared `val` (fixed once constructed) or `var` (mutable).
Construction sets every field, positionally or by name: `Point(10, 20)`,
`Point(x: 10, y: 20)`, or `Point(y: 20, x: 10)`. Positional arguments come
first, then named ones; each field is given once, and all must be given
unless it has a default (below).
Arguments are evaluated left to right in source order. A struct exported from a
module works the same way (`geo.Point(x: 1, y: 2)`). Named arguments need a
callee that is statically a struct: not a function, method, native, or a struct
held in a variable (`E0062`). Storing to a `val` field is a
compile error (`Cannot modify immutable field 'Point.x'`) when the receiver is a
constructor call, `self` in a method, or a `val` bound from a constructor call
(directly or through other `val`s), and a runtime error otherwise.

A field may carry a default, `var retries = 3`, and defaulted and required
fields may come in any order. Positional arguments fill fields in order, so a
defaulted field before a required one can only be skipped with named
arguments. An omitted field takes its default, evaluated on every construction
in the struct's defining module: module globals are visible, other fields are
not. A dynamic call such as `T("h")` fills omitted trailing defaults at run
time.

`Point(..base, y: 5)` builds a new `Point` from `base`, taking every field from
it except the named ones (a default is not applied). `..base` must come first
and only named arguments may follow it. The copy is shallow (fields holding
arrays or instances stay shared with `base`), and it can replace `val` fields.
A `base` that isn't an instance of the same struct is a runtime error (`'..' expects a Point but got String.`).

An instance prints as its struct name and field values in declaration order,
`Point(10, 25)`; an instance already being printed shows as `Point(...)`.

A struct can't be named after a builtin type (`Array`, `String`, `Map`,
`Set`, `Number`, `Boolean`, `File`, `PriorityQueue`, `Deque`, `Error`).

#### Methods

```neon
use "std/math"

impl Point {
    fn len(self) {
        return math.sqrt(self.x * self.x + self.y * self.y)
    }

    fn origin() {
        return Point(0, 0)
    }
}

print(Point(3, 4).len())  // 5
print(Point.origin().x)   // 0
```

- `self` is the first parameter; assigning a field through `self` is visible
  to the caller. A method without `self` is static and is called on the type
  itself, e.g. `Point.origin()`. Calling a method the wrong way - a static
  method on a value, or an instance method on the type - is an error.
- Methods may be spread over several `impl` blocks for the same struct. An
  `impl` block must appear at the top level, and its type must be a declared
  struct or a builtin type. A method can't share a name with a field or with
  another method of the same struct.
- Methods belong to the struct they are declared for. Two modules' structs
  with the same name keep separate methods, and an exported struct carries its
  methods to the modules that import it. An `impl` block must be in the
  struct's own module: `impl utils.Point` is a compile error.
- Methods are registered before the program runs, so they can be called from
  code that appears before their `impl` block. A method body can see
  functions, structs, builtins, and top-level variables.

A builtin type (`Array`, `String`, `Map`, `Set`, `Number`, `Boolean`, `File`,
`Error`) can have an `impl` block too, adding an instance method callable on any value
of that type. A method can't share a name with a native method of the type -
that's a compile error, since a native method can never be redefined. Unlike
a struct, a builtin type only supports instance methods; every method must
take `self`.

An `impl` on a builtin type is program-wide: every module compiled after the
one declaring it sees the method, in dependency order.

```neon
impl Array {
    fn second(self) {
        return self[1]
    }
}

print([1, 2, 3].second())  // 2
```

#### Calling function-valued fields

A field holding a function can be called like a method, `s.f(x)`, but it does
not receive the instance - it's called with just the arguments given.

```neon
struct Adder {
    val add
}

val a = Adder(fn(x, y) { return x + y })
print(a.add(2, 3))  // 5
```

### Enums

```neon
enum Color {
    Red
    Green
    Blue
}

print(Color.Red)              // Color.Red
print(Color.Red == Color.Red) // true
print(Color.Red == Color.Green) // false

for c in Color.values() {
    print(c)
}

enum Shape {
    Circle(radius)
    Rect(w, h)
    Square
}

val r = Shape.Rect(1, 2)
print(r)                      // Shape.Rect(1, 2)
print(r.w)                    // 1
print(Shape.Circle(2) == Shape.Circle(2)) // true
```

- An enum must be declared at the top level. Access to a variant is always
  qualified (`Color.Red`); a bare `Color` is a compile error, as is an unknown
  variant (`Color.Purple`).
- Two variants are equal when they're the same variant of the same enum. A
  variant never equals a number, a string, or a same-named variant of a
  different enum.
- `Color.values()` returns a fresh array of every variant, in declaration
  order, each time it's called.
- A variant can carry named payload fields: `Circle(radius)`, `Rect(w, h)`.
  `Shape.Circle(2)` constructs one positionally, and `s.radius` reads a field
  (fields are immutable). A bare `Shape.Circle` is a constructor value you can
  pass around, e.g. `[1, 2].map(Shape.Circle)`. A payload variant prints as
  `Shape.Rect(1, 2)` and is equal to another of the same variant with equal
  fields. `Shape.values()` on an enum with payload variants is a compile error.
  `match` destructures them with `Shape.Rect(w, h)` patterns (see Match).
- Enums don't support `impl` blocks or explicit variant values.

### Modules

A file can export names with `pub` and another file can import them with `use`.

```neon
// lib/utils.n
pub val VERSION = 1
pub var counter = 0

pub fn double(x) {
    x * 2
}

pub fn bump() {
    counter += 1
}

pub struct Point {
    val x
    val y
}
```

```neon
// lib/my-math.n
pub fn square(x) = x * x
```

```neon
// main.n
use "lib/utils"
use "lib/my-math" as math

print(utils.double(21))   // 42
utils.bump()
print(utils.counter)      // 1
print(utils.Point(1, 2).x) // 1
print(math.square(5))     // 25
```

- `pub` goes before a top-level `fn`, `val`, `var`, `struct` or `enum`, and
  exports one name. Everything else stays private to the file.
- `use "path"` and `use "path" as name` are top-level statements. The
  module is bound to its file name (`lib/utils` becomes `utils`) or to the
  `as` name. A file name that isn't an identifier, like `my-math`, needs `as`.
- A path is relative to the importing file, and may start with `./`, `../` or
  `/`. `.n` is appended unless the path already ends in `.n`. In the REPL,
  paths resolve from the current directory. A `std/` path names one of the
  builtin modules (`std/math`, `std/file`, `std/stdin`, `std/pq`, `std/deque`, `std/time`, `std/json`, `std/random`, `std/env`, `std/log`; see
  [Standard Library](#standard-library)); any other `std/` path is a compile error.
- Exports are reached as `utils.name`. They are read-only from outside:
  `utils.counter = 5` and `utils.counter += 1` are compile errors. They are
  live, so `utils.counter` sees the updates the module makes.
- A module's enum is matched with `utils.Color.Red ->` or `u.Shape.Circle(r) ->`.
- A module is not a value: `val m = utils` is a compile error. So is an unknown
  export (`utils.nope`), or a call with the wrong number of arguments.
- Each module runs once, before the files that import it, in dependency order.
  Import cycles are compile errors.
- The browser build can't import files.

[`examples/modules/`](../examples/modules/) is a small multi-file program that
exports a struct, an enum and a variable, and imports a module under an alias.
Run it with `cargo run -- examples/modules/main.n`.

### Tests

A top-level `test "name" { ... }` declares a test:

```neon
fn add(a, b) {
    return a + b
}

test "add sums two ints" {
    assert(add(1, 2) == 3)
}
```

- `test` is a reserved word. The name must be a string literal.
- The body is checked like a function body with no parameters, so compile
  errors in it are reported. A `yield` directly in the body is `E0060`.
- A normal run never executes a test, and a test binds no name. Two tests may
  share a name. `neon test` runs them.
- A test is allowed only at the top level of a file: inside a function or block
  it is `E0064`, and `pub test` is an error.

#### Running tests

`neon test <paths...>` runs the tests in the given files. A directory is
walked for `*.n` files in name order.

```bash
neon test tests/ math.n
```

`neon test --filter <text> <paths...>` runs only the tests whose name
contains the text. The match is a case-sensitive substring. The flag may
stand before or after the paths. If it is given twice, the last one wins.
Tests that do not match are not run, listed or counted.

```bash
neon test --filter add math.n
```

- Each file gets a fresh VM. Its imports and top level run once, then its
  tests run in declaration order on that VM, so a test sees the globals the
  top level and earlier tests left. Only the entry file's tests run, not those
  of the modules it imports.
- A test fails on an uncaught runtime error or throw, or if it calls `exit`.
  Reaching the end, or `return`, passes.
- If the top level of a file fails (a runtime error or `exit`), the file name
  and the error are printed, none of its tests run, and the run fails.
- While a test body runs, what it sends to `print` and `write` is held back.
  A passing test's output is dropped. A failing test's output (after a
  runtime error or `exit`) is shown after its error under an `--- output ---`
  line, indented like the error. The line is left out when the test printed
  nothing. `write` output is shown as written. Top-level output and `eprint`
  are not held back, and a normal run is unchanged.

```
math.n
  ok    add sums two ints (0 ms)
  FAIL  add overflows (0 ms)
        [math.n:9:11] assertion failed: add(2, 2) == 5 (left: 4, right: 5)
          at test add overflows (math.n:9)
  FAIL  add rejects strings (0 ms)
        [math.n:2:14] Operands must be two numbers or two strings
          at add (math.n:2)
          at test add rejects strings (math.n:13)
        --- output ---
        trying add(1, "x")

3 tests: 1 passed, 2 failed (1 ms)
```

Files without tests print nothing. With `--filter`, a file with a matching
test still runs its imports and top level once. A file with no matching test
prints nothing, and its imports and top level do not run. It is still
compiled, so a compile error in it is still reported (65). When nothing
matches, the run prints `0 tests: ...` and exits 0. Exit codes:

| Code | Meaning |
|------|---------|
| 0 | every test passed |
| 1 | a test failed, or a file's top level failed |
| 64 | no paths given, or `--filter` without a value |
| 65 | a file did not compile |
| 66 | a path does not exist |
| 74 | a file or directory could not be read |

A missing path (66) stops the run before any test starts. Otherwise, when
several apply, 74 wins over 65 over 1.

## Code Examples

### Working with Arrays

```neon
val numbers = [5, 2, 8, 1, 9]

// Add elements
numbers.push(3)

// Access by index
print(numbers[0])

// Check if contains value
if numbers.contains(5) {
    print("Found 5!")
}

// Iterate
for num in numbers {
    print(num)
}

// Get length
print("Length: ${numbers.size()}")
```

### Working with Maps

```neon
val person = {
    "name": "Alice",
    "age": 30,
    "city": "New York"
}

// Access values
print(person["name"])

// Add new entries
person["email"] = "alice@example.com"

// Iterate over keys
for key in person {
    print("${key}: ${person[key]}")
}

// Iterate over entries, destructuring each [key, value] pair
for (key, value) in person {
    print("${key}: ${value}")
}

// Check if key exists
if person.contains("age") {
    print("Age: ${person["age"]}")
}

// Get all keys, values, or entries
val allKeys = person.keys()
val allValues = person.values()
val allEntries = person.entries()
```

### Working with Sets

```neon
// Create set with literal syntax
val numbers = #{1, 2, 3}
numbers.add(2)  // Duplicate ignored

print(numbers.size())  // 3

// Check membership
if numbers.contains(1) {
    print("Contains 1")
}

// #{} is an empty set; {} is an empty map
val empty = #{}
print(empty)  // #{}

// Set operations
val setA = #{1, 2, 3}
val setB = #{2, 3, 4}

val unionSet = setA.union(setB)         // #{1, 2, 3, 4}
val intersect = setA.intersection(setB) // #{2, 3}
val diff = setA.difference(setB)        // #{1}

// Check subset
if setA.isSubset(setB) {
    print("A is subset of B")
}

// Convert to array for iteration control
val asArray = numbers.toArray()
for i in 0..asArray.size() {
    print(asArray[i])
}
```

### String Operations

```neon
val text = "Hello World"

// String methods
print(text.size())                     // 11
print(text.toUpperCase())              // "HELLO WORLD"
print(text.toLowerCase())              // "hello world"
print(text.substring(0, 5))            // "Hello"
print(text.replace("World", "Neon"))   // "Hello Neon"

// Split into array
val words = "one,two,three".split(",")  // ["one", "two", "three"]
for word in words {
    print(word)
}

// Type conversions
val num = "42".toInt()
val pi = "3.14".toFloat()
val flag = "true".toBool()
```

## Standard Library

`String.fromCharCode(n)` and `Array(n, init)` need no import; a variable named `String` or `Array`
shadows them, same as any other name. Math, files, standard input and priority queues come from the
`std/` modules.

### Global Functions

- `print(value, ...)` - Output values to stdout (variadic)
- `write(value, ...)` - Like `print`, but with no trailing newline (variadic)
- `eprint(value, ...)` - Like `print`, but to stderr; does nothing in the browser build (variadic)
- `exit()` / `exit(code)` - Ends the program with `code`, an Int from 0 to 255 (default 0); anything else is a runtime error. Output so far is flushed. It is not an error: `catch` does not see it and no later code runs, in the entry or in modules. The CLI exits with the code and the REPL ends the session with it. The browser build reports success for 0, otherwise a failure `exit code <n>` with the output so far
- `assert(cond)` / `assert(cond, message)` - Return `nil` if `cond` is truthy, else raise an `Error`. The message is `assertion failed: <source>`, the first argument's text as written (comments dropped, whitespace runs collapsed to one space), or `message` if given. When that argument is a top-level `==`, `!=`, `<`, `<=`, `>` or `>=`, ` (left: <value>, right: <value>)` follows, the operands shown as `print` shows them and each evaluated once, with or without `message`. A user function named `assert` replaces the native and gets none of this
- `sleep(ms)` - Block the current thread for `ms` milliseconds

The builtin modules are imported like any other module and bound to their last path segment:
`use "std/math"` binds `math`, and `use "std/math" as m` binds `m`. A builtin module may also export values
written in Neon, like `math.PI`; they are used the same way.

### std/math Methods

The trig, `exp` and `log` functions never raise on out-of-domain input, unlike `sqrt`: they return `NaN` or an
infinity (`math.log(-1)` gives `NaN`, `math.log(0)` gives `-inf`, and `math.exp(1000)` gives `inf`).

- `math.abs(n)` - Absolute value (keeps ints as ints)
- `math.floor(n)` - Round down, returns an int (runtime error if the result doesn't fit in `i64` or is NaN)
- `math.ceil(n)` - Round up, returns an int (same error cases as `floor`)
- `math.sqrt(n)` - Square root
- `math.sin(n)`, `math.cos(n)`, `math.tan(n)` - Trigonometry in radians, returns a float
- `math.asin(n)`, `math.acos(n)`, `math.atan(n)` - Inverse trigonometry, returns a float in radians
- `math.atan2(y, x)` - Angle in radians of the point `(x, y)`, returns a float
- `math.exp(n)` - `e` raised to `n`, returns a float
- `math.log(n)`, `math.log2(n)`, `math.log10(n)` - Natural, base-2 and base-10 logarithm, returns a float
- `math.trunc(n)` - Round toward zero, returns an int (same error cases as `floor`)
- `math.PI` - The constant pi (`3.141592653589793`)
- `math.E` - Euler's number (`2.718281828459045`)
- `math.min(a, b, ...)` - Minimum value (variadic, keeps ints as ints)
- `math.max(a, b, ...)` - Maximum value (variadic, keeps ints as ints)
- `math.div(a, b)` - Floor division on two ints, returns an int; errors on a float argument, division by
  zero, or overflow (`math.div(i64::MIN, -1)`)
- `math.round(n)` - Round half away from zero, returns an int (same error cases as `floor`)
- `math.sign(n)` - `-1`, `0` or `1` as an int (`-0.0` is `0`; `NaN` is a runtime error)
- `math.gcd(a, b)` - Greatest common divisor of two ints, always non-negative (`gcd(0, 0)` is `0`);
  errors on a float argument or overflow
- `math.lcm(a, b)` - Least common multiple of two ints, always non-negative (`0` if either argument is
  `0`); errors on a float argument or overflow (`integer overflow in lcm()`)
- `math.mod(a, b)` - Euclidean modulo in `[0, |b|)`: an int for two ints, a float otherwise; errors if
  `b` is `0` or if either argument is infinite or `NaN`

**Example:**
```neon
use "std/math"

val abs = math.abs         // exports are values
print(abs(-5))             // 5
print([-1, 2].map(math.abs))  // [1, 2]
print(math.sqrt(16))       // 4
print(math.max(3, 7, 2))   // 7
print(math.div(7, 2))      // 3, integer division
print(math.round(2.5))     // 3
print(math.gcd(12, 18))    // 6
print(math.lcm(4, 6))      // 12
print(math.mod(-7, 3))     // 2
```

### std/file Methods

- `file.open(path)` - Open a file handle for `path`; returns a `File` (see [File](#file) for its methods)
- `file.exists(path)` - `true` if `path` is an existing file or directory, `false` otherwise; any other I/O error is a runtime error
- `file.remove(path)` - Delete the file at `path`; a missing path (`File not found: <path>`) or a directory (`Is a directory: <path>`) is a runtime error; a symlink is removed, not its target
- `file.list(dir)` - Array of the names (files and directories, no path prefix) in `dir`, sorted by name; a missing path (`File not found: <path>`), a non-directory (`Not a directory: <path>`) or an entry name that is not valid UTF-8 is a runtime error

These three, and `File.append`, error in the browser build.

### std/stdin Methods

- `stdin.read()` - All remaining standard input as a string, read to EOF (`""` once EOF is reached)
- `stdin.readLines()` - Array of lines from standard input, split the same way as `File.readLines()`

**Example:**
```neon
// echo -e "a\nb" | neon script.n
use "std/stdin"

print(stdin.readLines())   // [a, b]
```

### std/time Methods

- `time.millis()` - Milliseconds on a monotonic clock, as an int. The start point is arbitrary, so only
  differences are meaningful. A runtime error in the browser build.

**Example:**
```neon
use "std/time"

val start = time.millis()
sleep(10)
print(time.millis() - start >= 10)   // true
```

### std/json Methods

- `json.parse(text)` - Parses JSON text. An object becomes a Map with string keys in source order, an array an
  Array, a string a String, `true`/`false` a Boolean and `null` nil. A number with no fraction or exponent that
  fits an `i64` is an Int, any other number a Number. Invalid JSON, trailing text, or a non-string argument is a
  runtime error; a parse error reads `json.parse: <message>` with the line and column. A number too large for an
  f64 (`1e400`) is a runtime error `json.parse: number out of range: ...` with no line or column.
- `json.stringify(value)` / `json.stringify(value, indent)` - Writes a value as JSON text, compact, or
  pretty-printed with `indent` spaces (an Int from 1 to 16). Accepts nil, Boolean, Int, Number, String, Array and
  Map with string keys; a Number with no fraction writes as `1.0`, an Int as `1`. Any other type, a non-string
  map key, a NaN or infinite Number, a bad indent, or a value that contains itself is a runtime error reading
  `json.stringify: <message>`.

**Example:**
```neon
use "std/json"

print(json.parse("{\"a\": 1, \"b\": [true, null]}"))   // {a: 1, b: [true, nil]}
print(json.stringify({"a": 1, "b": [true, nil]}))        // {"a":1,"b":[true,null]}
```

### std/random Methods

A small seedable generator (splitmix64) for games and simulations; it is not cryptographically secure. Each VM has
its own generator, and a seed lasts for the VM: the program run, or in the REPL and the browser `NeonVM`, every
line. The same seed gives the same sequence on every platform. Without a seed the native
build seeds itself from the system clock on first use; the browser build has no clock, so any call before
`random.seed(n)` is a runtime error.

- `random.seed(n)` - Seeds the generator with the Int `n` and restarts the sequence; returns nil.
- `random.int(lo, hi)` - A random Int `x` with `lo <= x < hi`. Both bounds must be Ints, and `lo` must be less
  than `hi`; anything else is a runtime error.
- `random.float()` - A random Number `x` with `0 <= x < 1`.
- `random.choice(xs)` - A random element of an Array. An empty array or a non-array is a runtime error.
- `random.shuffle(xs)` - Shuffles an Array in place and returns the same array. A non-array is a runtime error.

**Example:**
```neon
use "std/random"

random.seed(42)
print(random.int(1, 7))                       // a die roll, the same on every run
print(random.choice(["red", "green", "blue"]))
print(random.shuffle([1, 2, 3, 4, 5]))
```

### std/env Methods

- `env.get(name)` - The environment variable `name` as a String, or nil when it is unset. A non-String argument,
  or a variable whose value is not valid Unicode, is a runtime error.
- `env.vars()` - A Map of every environment variable, name to value. Variables that are not valid Unicode are
  skipped.

Both are runtime errors in the browser build, which has no environment.

**Example:**
```neon
use "std/env"

print(env.get("HOME"))             // /home/me
print(env.get("NO_SUCH_VAR_XYZ"))  // nil
print(env.vars().contains("PATH")) // true
```

### std/log Methods

`std/log` is written in Neon and has no native methods.

- `log.debug(message)`, `log.info(message)`, `log.warn(message)`, `log.error(message)` - Write
  `[<level>] <message>` to stderr with `eprint`. The message is any value, printed as `print` prints it.
- `log.setLevel(name)` - Drop messages below `"debug"`, `"info"`, `"warn"`, `"error"` or `"off"` (all
  messages). The default is `"info"`. Any other argument throws an `Error` naming the valid levels.
- `log.level()` - The current level name.

The level is program-wide: every module that imports `std/log` shares it. Messages carry no timestamp.

**Example:**
```neon
use "std/log"

log.info("started")      // stderr: [info] started
log.debug("hidden")      // dropped at the default level
log.setLevel("debug")
log.debug("shown")       // stderr: [debug] shown
print(log.level())       // debug
```

### std/pq Methods

- `pq.new()` - New, empty min-priority-queue; returns a `PriorityQueue` (see
  [PriorityQueue Methods](#priorityqueue-methods) for its methods)

**Example:**
```neon
use "std/pq"

val queue = pq.new()
queue.push(2, "b")
queue.push(1, "a")
print(queue.pop())   // a
```

### std/deque Methods

- `deque.new()` - New, empty double-ended queue; returns a `Deque` (see
  [Deque Methods](#deque-methods) for its methods)

**Example:**
```neon
use "std/deque"

val d = deque.new()
d.pushBack(1)
d.pushFront(0)
print(d.popFront())   // 0
```

### String Methods

- `.size()` - String length (character count)
- `.isEmpty()` - Whether the string has no characters
- `.substring(start, end)` - Extract substring (supports negative indices)
- `.replace(old, new)` - Replace all occurrences
- `.split()` - Split on runs of Unicode whitespace, dropping leading and trailing empties
- `.split(separator)` - Split into array
- `.toUpperCase()` - Convert to uppercase
- `.toLowerCase()` - Convert to lowercase
- `.toInt()` - Convert to integer
- `.toInt(radix)` - Parse in base 2 to 36 (`"ff".toInt(16)` is 255); an invalid digit or radix is a runtime error
- `.toIntOrNil()` / `.toIntOrNil(radix)` - Like `toInt`, but nil where the text is not an integer; a bad radix is still a runtime error
- `.toFloat()` - Convert to float
- `.toBool()` - Convert to boolean (case-insensitive)
- `.trim()` - Remove leading and trailing whitespace
- `.lines()` - Split on `\n`, stripping the `\r` of a `\r\n` ending (a lone trailing `\r` is kept) and dropping one trailing empty line
- `.ints()` - Every integer in the string (ASCII digits) as an array of ints; a `-` right before the digits is a sign unless a digit comes before the `-`, so `"2-4".ints()` is `[2, 4]`; a number that does not fit `i64` is a runtime error
- `.isDigit()` - True for a non-empty string of ASCII digits only
- `.isUpper()` - True for a non-empty string whose characters are all uppercase by Unicode case (`"É"` counts; digits, spaces and punctuation do not)
- `.isLower()` - True for a non-empty string whose characters are all lowercase by Unicode case (`"é"` counts; digits, spaces and punctuation do not)
- `.reverse()` - The characters in reverse order
- `.startsWith(prefix)` / `.endsWith(suffix)` - Check prefix / suffix
- `.startsWith(prefix, from)` - Check for `prefix` at character index `from`, without copying the string. A negative `from` counts from the end (clamped at 0); a `from` past the end gives `false`; a `from` that is not a whole number is a runtime error
- `.indexOf(substring)` - Position of the first occurrence, or `-1`
- `.indexOf(substring, from)` - As `indexOf`, searching from character index `from` (same rules as `startsWith`, but past the end gives `-1`); the result is still an index into the whole string
- `.charCodeAt(index)` - Unicode code point of the character at `index`
- `String.fromCharCode(n)` - One-character string for the Unicode code point `n`
- `.repeat(n)` - Concatenate the string with itself `n` times (`n` a non-negative integer)
- `.padStart(len, fill)` / `.padEnd(len, fill)` - Pad with `fill` (cycled, non-empty) until `len` chars long
- `.lastIndexOf(substring)` - Position of the last occurrence, or `-1`
- `.contains(substring)` - Whether `substring` occurs anywhere in the string
- `.chars()` - Array of the string's characters, each a one-character string

An index into a string, array or range must be a whole number: a float such as `2.0` is accepted, but a fractional index or NaN is a runtime error (`Array index must be an integer, got 1.9.`). `/` always gives a float, so use `math.div(n, 2)` to halve an index.

Strings are indexable by character: `s[i]` returns the character at index `i` as a one-character
string, and a negative index counts from the end (`s[-1]` is the last character). An index outside
the string's bounds is a runtime error. Strings are immutable, so index assignment (`s[i] = v`) is
also a runtime error. Indexing with a range slices like `substring`, and an inclusive range includes its end. Inside the brackets either bound may be left out: `s[2..]` runs to the end and `s[..2]` starts at 0 (`s[..]` is the whole string); `..=` needs its end. `for ch in s` iterates the string's characters in the same order as `.chars()`.

**Example:**
```neon
val text = "Hello World"
print(text.toUpperCase())             // "HELLO WORLD"
print(text.substring(0, 5))           // "Hello"
print("one,two,three".split(","))     // ["one", "two", "three"]
print("42".toInt() + 8)               // 50
print(text[0])                        // "H"
print(text[-1])                       // "d"
for ch in "abc" {
    print(ch)
}
```

### Array Methods

An array index must be a whole number (see String Methods).

- `.push(value)` - Add element to end
- `.pop()` - Remove and return the last element (`nil` if empty)
- `.insert(index, value)` - Insert `value` before the element at `index`, shifting the rest right; `index` may equal `size()` to append, negative indices count from the end, out of range is a runtime error
- `.remove(value)` - Remove the first element equal to `value` (same equality as `==`); returns `true` if one was removed, `false` otherwise
- `.removeAt(index)` - Remove and return the element at `index`; negative indices count from the end, out of range is a runtime error
- `.size()` - Get array length
- `.isEmpty()` - Whether the array has no elements
- `.contains(value)` - Check if contains value
- `.indexOf(value)` - Position of the first match, or `-1`
- `.sort()` / `.sort(cmp)` / `.reverse()` - Sort (returns the same array) / reverse in place
- `.sorted()` / `.sorted(cmp)` / `.reversed()` - Like `sort` / `reverse`, but return a new array and leave the receiver unchanged
- `.concat(other)` - New array of the receiver's elements followed by `other`'s (an array, else a runtime error); neither is changed
- `.toSet()` - New set of the elements; an element that is not a valid set element is a runtime error
- `.toMap()` - New map from `[key, value]` elements, a later pair with the same key winning; an element
  that is not an array of exactly two elements, or whose key is not a valid map key, is a runtime error
- `.sortBy(fn)` - New array sorted ascending by `fn`'s key for each element (stable); the receiver
  is unchanged. Keys must be all numbers, all strings or all arrays (arrays order lexicographically)
- `.minBy(fn)` / `.maxBy(fn)` - First element with the smallest / largest key from `fn`, or `nil` on
  an empty array. Keys must be all numbers, all strings or all arrays
- `.groupBy(fn)` - Map from each element's key (from `fn`) to an array of the elements that produced
  it, in first-key insertion order. Keys must be valid map keys
- `.tally()` - Map from each distinct element to how many times it occurs, in first-occurrence order.
  Elements must be valid map keys
- `.distinct()` - New array without repeated elements, keeping the first of each. Elements must be
  valid map keys
- `.scan(initial, fn)` - Like `reduce`, but returns every running accumulator as a new array, starting
  with `initial` (one element longer than the receiver)
- `.windowed(n)` - New array of every `n` consecutive elements, sliding one at a time; `[]` if `n` is
  larger than the array; `n` must be an integer >= 1
- `.takeWhile(fn)` - New array of the leading elements for which `fn` is truthy, stopping at the first that isn't
- `.dropWhile(fn)` - New array of the elements from the first one for which `fn` is falsy onwards
- `.partition(fn)` - `[matching, nonMatching]`: two new arrays split by whether `fn` is truthy
- `.slice(start, end)` - New array of the elements from `start` up to `end` (supports negative indices)
- Indexing with a range (exclusive or inclusive) is the same as `.slice(start, end)`; an inclusive end of -1 runs through the last element. Inside the brackets either bound may be left out (see Ranges). Assigning to a range index is a runtime error
- `.join(delimiter)` - Join the elements into a string
- `.sum()`, `.min()`, `.max()` - Sum, minimum, maximum of the elements. `.sum()` is an int if every
  element is an int, a float if any element is a float (an int sum outside `i64` raises an overflow
  error); `.min()`/`.max()` return the chosen element unchanged. They compare numbers, strings or
  arrays (lexicographically, a prefix is less)
- `.product()` - Product of the elements, `1` for an empty array. Typed like `.sum()`: an int if every
  element is an int, a float if any element is a float; an int product outside `i64` raises
  `integer overflow in *`
- `.map(fn)` - New array with `fn` applied to each element
- `.filter(fn)` - New array of the elements for which `fn` is truthy
- `.reduce(initial, fn)` - Fold the array from the left, calling `fn(accumulator, element)`
- `.forEach(fn)` - Call `fn` with each element in order; returns `nil`
- `.flatMap(fn)` - New array concatenating the arrays `fn` returns for each element; a `fn`
  returning a non-array is a runtime error (`flatMap() callback must return an array, got number`)
- `.find(fn)` - First element for which `fn` is truthy, or `nil`
- `.findIndex(fn)` - Index of the first element for which `fn` is truthy, or `-1`
- `.count(fn)` - How many elements `fn` is truthy for
- `.some(fn)` / `.every(fn)` - Whether `fn` is truthy for any / all elements; stop calling `fn` after
  the deciding element. `some` is `false` and `every` is `true` on an empty array
- `.flat()` - New array with one level of nested arrays spliced in; other elements kept as they are
- `.copy()` - Shallow copy: a new array with the same elements (heap values like nested arrays are
  still shared)
- `.take(n)` / `.drop(n)` - New array of the first `n` elements / with the first `n` elements
  removed, clamped to the array's length; `n` must be a non-negative integer
- `.combinations(k)` - New array of every `k`-element subset of the positions, in index order (equal
  elements are distinct positions); `k` must be a non-negative integer, and `k` above `size()` gives `[]`;
  more than 100,000,000 subsets is a runtime error
- `.permutations()` - New array of every ordering of the elements, in index order starting with the
  array itself (equal elements are distinct positions); an empty array gives `[[]]`; more than
  100,000,000 orderings is a runtime error
- `.first()` / `.last()` - First / last element, or `nil` if the array is empty
- `.chunked(n)` - New array of arrays of `n` elements each; the last chunk may be shorter; `n` must
  be an integer >= 1
- `.zip(other)` - New array pairing each element with the element at the same position in `other`
  (an array or range), stopping at the shorter length; anything else is a runtime error
  (`zip() other must be an array or range, got number`)
- `.withIndex()` - New array of `[index, element]` pairs
- `Array(n, init)` - New array of `n` elements. If `init` is a closure or function, it's called with
  each index from `0` to `n - 1` and its result becomes that element; otherwise `init` is stored (the
  same reference, for a heap value) in every element. `n` must be a non-negative integer

**Example:**
```neon
val arr = [1, 2, 3]
arr.push(4)
print(arr.size())          // 4
print(arr.contains(2))     // true
print(arr.map(fn(x) { return x * 2 }))          // [2, 4, 6, 8]
print(arr.filter(fn(x) { return x % 2 == 0 }))  // [2, 4]
print(arr.reduce(0, fn(acc, x) { return acc + x }))  // 10

val nums = [3, 1, 2]
print(nums.sort())                              // [1, 2, 3], same array as nums
print([3, 1, 2].sort(fn(a, b) { return b - a })) // [3, 2, 1]

print(Array(3, 0))                           // [0, 0, 0]
print(Array(3, fn(i) { return i * i }))      // [0, 1, 4]
val grid = Array(2, fn(y) { return Array(2, ".") })
grid[0][0] = "#"
print(grid)                                  // [["#", "."], [".", "."]]
```

`map`, `filter`, `reduce` and `sort` accept a named function, a closure, or a
lambda, and can call back into other Neon functions (including nested
`map`/`filter`/`reduce`/`sort` calls). `map`, `filter`, `reduce` and `forEach`
callbacks nest as deep as the general call depth allows. The callbacks of the
other callback-taking methods (such as `sort`, `flatMap` and `find`) nest at
most 32 levels deep before reporting a "Stack overflow" error.

With no argument, `sort()` sorts in place and returns the same array. Numbers
sort ascending among themselves, strings alphabetically, and arrays
lexicographically with a prefix first. Mixed elements fall into buckets in this
order: numbers, then strings and other objects, then arrays, then booleans and
`nil` (arrays have their own bucket, so they never mix with strings). Arrays nested
in arrays order by this same default order, so `sort()`, `sortBy`, `minBy` and `maxBy`
never raise an error on array contents. `min()` and `max()` use the `<` ordering, so
they raise an error on elements it cannot compare. With a comparator `sort(fn(a, b) { ... })`, the
function is called with pairs of elements; a negative result puts `a` first, a
positive result puts `b` first, and `0` keeps their existing order (the sort is
stable). The comparator must return a number.

### Range Methods

A range index must be a whole number (see String Methods).

- `.size()` - Number of integers the range covers, computed from its bounds
- `.isEmpty()` - Whether the range covers no integers
- `.contains(value)` - Check if value is an integer within the range, computed from its bounds
- `.toArray()` - Convert to an array
- `.step(k)` - Array of the range's values from its start, every k-th, honoring the end bound; `k` must be a nonzero integer; a negative `k` walks down from the start to the end
- `.slice(start, end)`, `.join(delimiter)`, `.indexOf(value)`, `.sum()`, `.min()`, `.max()`, `.map(fn)`, `.filter(fn)`, `.reduce(initial, fn)`, `.forEach(fn)`, `.flatMap(fn)`, `.take(n)`, `.drop(n)`, `.first()`, `.last()`, `.chunked(n)`, `.zip(other)`, `.withIndex()`, `.sortBy(fn)`, `.minBy(fn)`, `.maxBy(fn)`, `.groupBy(fn)`, `.tally()`, `.takeWhile(fn)`, `.dropWhile(fn)`, `.partition(fn)`, `.distinct()`, `.scan(initial, fn)`, `.windowed(n)` - Same as the Array methods, applied to the range's elements

Ranges are immutable: `.push()`, `.pop()`, `.sort()`, `.reverse()` and index assignment (`r[i] = v`) are all runtime errors.

**Example:**
```neon
val r = 1..4
print(r.size())            // 3
print(r.contains(2))       // true
print(r.toArray())         // [1, 2, 3]
print(r.map(fn(x) { return x * 2 }))  // [2, 4, 6]
```

### Map Methods

- `.size()` - Number of entries
- `.isEmpty()` - Whether the map has no entries
- `.copy()` - Shallow copy: a new map with the same entries in the same order (heap values like nested
  arrays are still shared)
- `.contains(key)` - Check if key exists
- `.get(key)` - Value for `key`, or `nil` if absent
- `.remove(key)` - Remove `key` and return its value
- `.keys()` - Get array of keys
- `.values()` - Get array of values
- `.entries()` - Get array of [key, value] pairs
- `.forEach(fn)` - Call `fn(key, value)` for each entry in insertion order
- `.map(fn)` - Array of `fn(key, value)` for each entry
- `.filter(fn)` - New map of the entries for which `fn(key, value)` is truthy
- `.mapValues(fn)` - New map with the same keys and `fn(key, value)` as each value
- `.some(fn)` - Whether `fn(key, value)` is truthy for any entry; stops at the first
- `.every(fn)` - Whether `fn(key, value)` is truthy for every entry; stops at the first that isn't
- `[key]` - Direct index access to get/set values

A key can be a string, number, boolean, enum variant, array, or struct instance (same rule for set elements). An
instance is keyed by identity: only the same object matches, a distinct instance with equal fields misses,
changing a field doesn't affect lookup, and `keys()` returns the original object. An
enum variant with payload fields is a valid key only if each field is itself a valid key. An
array key is copied into a frozen value when it's inserted — comparisons go by content, and
mutating the original array afterwards doesn't change the stored key. Every element of an array
key must itself be a valid key, and a self-referencing array is a runtime error.

**Example:**
```neon
val map = {"a": 1, "b": 2, "c": 3}
print(map.keys())         // ["a", "b", "c"]
print(map.values())       // [1, 2, 3]
print(map.size())         // 3
print(map["a"])           // 1
```

### Set Methods

A set is hashed, so its order is unspecified: it is insertion order until a `remove`, which moves the
last element into the gap. Printing, `toArray`, for-in and the callbacks all use that order. Sort first
(`s.toArray().sorted()`) when the order matters; `==` ignores order.

- `.add(value)` - Add element (returns true if added, false if duplicate)
- `.remove(value)` - Remove element (returns true if removed, false if not found)
- `.contains(value)` - Check if contains value
- `.size()` - Number of elements
- `.isEmpty()` - Whether the set has no elements
- `.clear()` - Remove all elements
- `.copy()` - Shallow copy: a new set with the same elements in the same order
- `.union(other)` - Set union
- `.intersection(other)` - Set intersection
- `.difference(other)` - Set difference
- `.isSubset(other)` - Check if this set is a subset of another
- `.toArray()` - Convert set to array
- `.map(fn)` - New set of `fn(element)` for each element; duplicates collapse, and a result that is not a valid set element is a runtime error
- `.filter(fn)` - New set of the elements `fn` is truthy for
- `.forEach(fn)` - Call `fn` with each element; returns nil
- `.some(fn)` / `.every(fn)` - Whether `fn` is truthy for any / every element (stops early; false / true on an empty set)
- `.count(fn)` - How many elements `fn` is truthy for

**Example:**
```neon
val set = #{1, 2}
print(set.size())         // 2
print(set.contains(1))    // true

val arr = set.toArray()
print(arr)                // [1, 2] (order is unspecified)
```

### File

- `.read()` - Whole file as a string
- `.readLines()` - Array of lines
- `.write(text)` - Create the file with `text`; a runtime error if it already exists
- `.append(text)` - Add `text` to the end of the file, creating it if missing; errors in the browser build

### PriorityQueue Methods

- `.push(priority, value)` - Add `value` with the given `priority` (a number); returns `nil`
- `.pop()` - Remove and return the value with the smallest priority, or `nil` if empty. Equal
  priorities pop in insertion order
- `.popEntry()` - Like `.pop()`, but returns `[priority, value]`; `nil` if empty
- `.peek()` - Same as `.pop()` but leaves the queue unchanged
- `.size()` - Number of entries
- `.isEmpty()` - Whether the queue has no entries

**Example:**
```neon
use "std/pq"

val queue = pq.new()
queue.push(3, "c")
queue.push(1, "a")
queue.push(2, "b")
print(queue.pop())   // a
print(queue.pop())   // b
print(queue.pop())   // c
print(queue.pop())   // nil
```

### Deque Methods

- `.pushBack(value)` / `.pushFront(value)` - Add `value` at the back or front; returns `nil`
- `.popFront()` / `.popBack()` - Remove and return the front or back value, or `nil` if empty
- `.peekFront()` / `.peekBack()` - Same, but leave the deque unchanged
- `.rotate(n)` - Move `n` elements from the back to the front (from the front to the back if `n` is negative); `n` is taken modulo the size; returns `nil`
- `.size()` - Number of elements
- `.isEmpty()` - Whether the deque has no elements

`for x in d` visits the elements front to back and leaves the deque unchanged.
Prints the elements front to back, e.g. `Deque[1, 2]`. Equality is identity.

**Example:**
```neon
use "std/deque"

val d = deque.new()
d.pushBack(1)
d.pushBack(2)
d.pushFront(0)
print(d)             // Deque[0, 1, 2]
print(d.popBack())   // 2
print(d.popFront())  // 0
```

### Error Methods

- `Error(message)` - New error value; it prints as `Error: <message>`
- `trace()` - The call trace captured when the error was first thrown or raised, one
  `  at <function> (line <n>)` line per frame, innermost first; `""` if it never was

An `Error` has two fields: `message`, the text given to `Error(message)`, and `line`, the line of that
capture, or `nil` if it never was thrown.

### Generator Methods

- `.next()` - Run the generator to its next `yield` and return the yielded value; at the end of the body,
  return its `return` value (`nil` if none). A runtime error on a finished or running generator
- `.isDone()` - `true` once a `next()` has run the generator past its end

### Type Conversions

**Number Methods:**
- `.toString()` - Convert to string
- `.toString(radix)` - Int to digits in base 2 to 36 (`(-5).toString(2)` is `"-101"`); a float or bad radix is a runtime error
- `.toInt()` - Convert to int (truncates a float)
- `.toFloat()` - Convert to float

**Boolean Methods:**
- `.toString()` - Convert to string

**Example:**
```neon
val n = 42
print(n.toString())       // "42"

val b = true
print(b.toString())       // "true"
```

## Using the REPL

```bash
cargo run
```

Run with no arguments to start an interactive REPL. It reads one physical line per entry, so a
`struct`, `enum`, or `impl` body must fit on that line (e.g. `struct P { val x }` or
`impl P { fn f(self) { return 1 } }`) — it can't be split across multiple lines the way a file can.
Multiple statements can still share a line wherever the syntax allows it. It keeps state between
entries:

- A `val`, `var`, `fn`, `struct`, `enum`, or `impl` from an earlier line is visible to later
  ones.
- A line that fails to compile leaves earlier definitions untouched and defines nothing of
  its own.
- A line that fails at runtime keeps any assignments it made to earlier globals, but drops
  the names it tried to introduce; re-entering the line works.
- A later line may redeclare an earlier `val`, `var`, or `fn` — a function defined between
  the two still sees the value it closed over. Structs and enums can't be redeclared, and
  an existing method can't be redefined, though `impl` blocks accumulate.
- Methods persist across lines. A line that fails at runtime adds none of the
  methods it defined.
- Type `exit` or press Ctrl+D (EOF) to quit.

## Benchmarks

`benches/` holds paired `<name>.n` / `<name>.py` benchmarks (fib, closures, structs, collections, sieve, and more)
that implement the same algorithm in Neon and in plain Python, so the two can be timed head to head.

```bash
cargo build --release
python3 benches/run.py               # all benchmarks
python3 benches/run.py fib strings   # run a subset by name
python3 benches/run.py --runs 10     # timed runs per benchmark (default 5)
```

This prints a table with mean, stddev, min, and median per language plus the Neon/Python ratio, and fails if the two
implementations disagree on the result. Charts tracking these benchmarks over time are published at
[patbuc.github.io/neon/dev/bench](https://patbuc.github.io/neon/dev/bench/), updated on every push to `main`.

To add a benchmark, write `benches/<name>.n` and `benches/<name>.py` doing the same work, each reading the problem
size from the first argument with a small default and printing one integer checksum, then register a driver size for
it in `BENCHMARKS` in `benches/run.py`. The `.n` file's `// Expected:` checksum, at its default size, runs as part of
`cargo test`.
