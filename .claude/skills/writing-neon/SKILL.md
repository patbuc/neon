---
name: writing-neon
description: Use when writing, editing, or debugging Neon source files (`.n`) — test scripts in tests/scripts/, benchmarks in benches/, or examples in docs. Lists where Neon differs from JS/Kotlin/Swift/Lox and the exact native methods that exist. Not for work on the Rust compiler/VM itself.
---

# Writing Neon

Neon looks like JS/Kotlin, but many guesses from those languages fail to
compile. Check this list before writing a construct you haven't seen in Neon
before.

## Find a real example first

`tests/scripts/` has 200+ verified programs; the file names say what they
cover (`for_in_map_keys.n`, `impl_static_method.n`, `closure_counter.n`,
`string_interpolation_nested.n`, ...); `aoc_*.n` are whole-puzzle examples. Grep there before using a construct
you're unsure of:

```bash
grep -rl "#{" tests/scripts/
```

Then run what you wrote: `cargo run -q -- file.n`. `cargo run -q -- --check file.n` compiles without
running, and a PostToolUse hook runs it automatically after an edit, feeding compile errors back — it
won't catch runtime-only errors (e.g. `"n=" + 3`), so still run the script.

New or edited scripts under `tests/scripts/` and `benches/` must also pass `cargo run -- fmt --check
file.n`; the same hook runs it after the compile check and blocks on an unformatted file, so just run
`cargo run -- fmt file.n` to fix it.

## Where guesses go wrong

**Statements and lines**
- A newline ends a statement. No semicolons (`val x = 1;` is an error), and
  there's no way to put two statements on one line.
- Foreign forms get an E0063 error naming the Neon one: `let`/`const` (use `val`/`var`),
  `class` (use `struct`/`impl`), a trailing `i++`/`i--` (use `+= 1`/`-= 1`), `;`, `=>`, and a
  C-style `for (init; cond; step)` (use `for i in 0..n { }`).
- A line continues only if it **ends** with a binary operator, except a line
  that **begins** with `.` or `?.` (not `..`/`..=`), which continues the previous
  statement as a method chain; a blank or comment line in between still ends
  it. A line beginning with `+`, `&&`, etc. is still an error. Open `(`, `[`,
  `{` can span lines. For example:
  ```neon
  val ys = [1, 2, 3]
      .map { it * 2 }
      .filter { it > 2 }
  ```
- Comments are `//` only; no `/* */`.

**Declarations**
- `val` (immutable) and `var` (mutable). No `let`, `const`.
- Function parameters are immutable; copy to a `var` to modify.
- `fn name(a, b) { ... }`. A function's last expression statement is its
  return value, with no `return` needed; a bare `return` or any other kind of
  last statement returns `nil`. Lambdas are `fn(x) { x * 2 }`; no `=>`
  arrows. A named function or method whose whole body is one expression can
  skip the braces with `fn name(a, b) = expr` (lambdas can't use `= expr`). A
  statement starting with `fn(` is always a lambda, not a declaration, so it
  can be called right away: `fn(x) { print(x) }(5)`.
- A function literal that's a call's last argument can be written as a
  trailing block instead: `xs.map { it * 2 }`, `xs.reduce(0) { acc, x -> acc + x }`,
  `twice { print("hi") }`. Named params use a `name, name ->` header, and a
  param can be a tuple pattern (`acc, (a, b) ->`, like `val (a, b) = ...`); with no
  header, the block gets an implicit `it` parameter only if its body reads a
  free `it` (a block with its own `it` — a parameter or `val`/`var it` —
  doesn't; nested blocks each bind their own `it`; a `for it in ...` loop
  variable only exists inside that loop's body); a block that mentions no
  `it` takes zero params. A headerless block drops extra arguments
  (`(0..3).map { [] }` is fine) but still errors on too few; named
  functions, `fn` literals and blocks with a header stay strict. `return` inside returns from the block. Not
  allowed in `if`/`while` conditions or a `for ... in` collection —
  parenthesize the call instead.
- Struct fields are listed one per line as `val x` or `var y`, no commas or
  types: `struct Point {` / `val x` / `var y` / `}`. Construct with `Point(1, 2)` or by name,
  in any order: `Point(y: 2, x: 1)`, `geo.Point(x: 1, y: 2)`. Positional arguments
  come first, then named; every field must be given unless it has a default
  (`var retries = 3`, any field order; a defaulted field before a required one
  is skipped only by name). The default is evaluated per construction in the
  struct's module scope: globals yes, other fields no. Named arguments need a
  callee that is statically a struct (not a function, method, native, or a struct
  in a variable; E0062). Arguments evaluate left to right in source order.
  Storing to a `val` field is an error (E0015 at compile time when the receiver
  is a constructor call, `self`, or a `val` bound from one; else at runtime).
- Struct update copies an instance with changes: `Point(..base, y: 5)`. `..base`
  comes first, only named arguments follow, the copy is shallow, and it may
  replace `val` fields; omitted fields come from `base`, not the default. A
  base of another type is a runtime error.
- An instance prints as `Point(1, 2)` (name, then field values in declaration order); one
  already being printed shows as `Point(...)`.
- Methods live in `impl Point { fn len(self) { ... } }`; `self` is an
  explicit first parameter. A method without `self` is static (`Point.origin()`).
  No classes, inheritance, `this`, or `new`.
  An `impl` must be in the struct's own module (`impl utils.Point` is an error);
  `impl Array` and other builtin impls are program-wide for modules compiled after.
- Enum variants are declared like struct fields, conventionally one per line,
  no commas: `enum Color {` / `Red` / `Green` / `}`. Top level only. Access is
  always qualified (`Color.Red`); a bare `Color` is a compile error.
  `Color.values()` returns a fresh array of every variant in declaration
  order (a compile error if any variant has a payload). A variant can take named
  payload fields: `Rect(w, h)`; construct with `Shape.Rect(1, 2)` (a bare
  `Shape.Rect` is a constructor value), read with `s.w` (immutable). Prints
  `Shape.Rect(1, 2)`; equality is structural. No `impl` blocks or explicit
  variant values.
- `use` and `pub` are keywords (`import` and `export` are plain identifiers). `use "path"` and `use "path" as name`
  are top level only. The path resolves relative to the importing file (the current
  directory in the REPL) with `.n` appended, and a missing file or an
  import cycle is a compile error. A file name that isn't an identifier (`my-utils`) needs `as`.
  Exports are reached as `utils.name` (or the `as` alias) and are
  read-only from outside the module. An unknown export, a module used as a value (`print(utils)`) and a
  wrong-arity call of an exported function are compile errors. Each module runs once, before its
  importers. `use "std/math"` (also `std/file`, `std/stdin`, `std/pq`, `std/deque`, `std/time`, `std/json`, `std/random`, `std/env`, `std/log`) binds a builtin module;
  any other `std/` path is a compile error.
  `pub` goes before a top-level `fn`, `val`, `var`, `struct` or `enum` (one
  plain name for `val`/`var`; not `impl`).
- `test "name" { ... }` is a top-level declaration; `test` is a reserved word. The name must be a string
  literal. The body is checked like a parameterless function body (`yield` directly in it is E0060), but a
  normal run never executes it, it binds no name, and duplicate names are allowed. Inside a function or
  block it is E0064, and `pub test` is an error. `cargo run -q -- test <paths...>` runs the tests of the
  given files (directories are walked for `.n`): each file on a fresh VM, top level once, then its tests in
  order. A test fails on an uncaught error, throw or `exit`; `assert(cond)` is the usual check.

**Control flow**
- Conditions are paren-free: `if x {`, `while x {`. Parentheses around a
  condition are just grouping, not required.
- Every branch and loop body needs braces: `if c print(1)` is a compile
  error; write `if c { print(1) } else { print(2) }`.
- `if`/`else` is also an expression: its value is the branch's last
  expression statement (`nil` if that branch's last statement isn't an
  expression). `else` is required in expression position — omitting it is a
  compile error (`if expression requires else`). The ternary (`c ? a : b`)
  stays the shorter form for one-liners.
- A branch ending in an `if`/`else` *statement* also yields `nil` — the
  parser can't tell it apart from a nested if-expression. Bind it to a
  `val` first (`val sign = if n > 100 { "big" } else { "small" }`) and use
  that as the branch's last statement instead.
- `for x in coll { }` is the only `for`; no C-style `for`. Count with a range
  instead: `for i in 0..n { }`. For-in over a map gives keys, or
  `[key, value]` pairs with `for (k, v) in m { }`. `val`/`var`/`for` also
  destructure a tuple pattern (`val (a, b) = [1, 2]`), `_` skipping a
  position; a non-array or wrong-size value is a runtime error (`Cannot
  destructure number into 2 names`). `break`/`continue` exist.
- No `switch` or `do`/`while`.
- `try { } catch (e) { }` and `throw <any value>`; `e` is exactly what was thrown, and runtime errors
  arrive as `Error` values (`Error(msg)`, `.message`, `.line`, `.trace()`). No `finally`. An uncaught
  throw exits 70. Calls inside a `try` body aren't tail calls; put the recursive call after the `try`.
- `match x { pattern, pattern -> body ... }` is an expression and a statement.
  A pattern is a number/string/bool/`nil` literal, `Enum.Variant`, an integer
  range (`1..5`, `1..=5`), `_`, or a bare name that binds the value
  (immutable, arm-scoped, always shadows; comma alternatives must bind the
  same names); an array pattern `[a, 1, _]` matches an array of exactly that
  length (`..` matches any number of elements, `..rest` binds a copy; never
  counts for coverage); a variant pattern `Shape.Rect(w, 0)` matches that
  variant and its fields by position against any sub-pattern (count must
  equal the field count; write a payload variant with parentheses, a unit
  variant without; no `..` inside); unguarded with only bindings/`_` it
  covers its variant, a refutable sub-pattern covers nothing; anything else
  (a call) is a compile error. A guard,
  `n if n > 0 -> body`, runs after the pattern, sees bindings, and falls
  through when false. A body is an expression or a `{ }` block. A match on an enum
  needs every variant or a `_`/unguarded binding arm; guarded arms never count; a repeated pattern or one after `_` is
  `unreachable pattern`. No matching arm is the runtime error
  `No match arm for <value>`.

**Operators**
- Compound assignment (`+=`, `-=`, `*=`, `/=`, `%=`, `**=`) works on variables
  (local, global, captured), fields (`o.n += 1`, `self.n += 1`), and indexes
  (`a[0] += 1`, `m["k"] += 1`), evaluating the target's object/index once. It's
  an expression whose value is the new value. No bitwise compound operators.
  There is no `++`/`--`; use `+= 1`/`-= 1`.
- `/` is always float division (`7 / 2` is `3.5`), even on two ints. Integer floor division is
  `math.div(a, b)` (`std/math`), not `math.floor(a / b)` — that round-trips through `f64` and loses precision
  past 2^53.
- A decimal literal with no `.`/exponent (and hex/bin/oct literals) is an int; one with a `.` or
  exponent is a float. `+ - * %` on two ints give an int and raise `integer overflow in <op>` if the
  result doesn't fit `i64`; any float operand makes the result a float.
- `**` is power. `& | ^ ~ << >>` are bitwise and always give an int (float operands truncated). A `<<`/`>>` count outside 0 to 63 raises `shift count <n> out of range in <op>`.
  `c ? a : b` works.
- `+` needs two numbers or two strings: `"n=" + 3` is a runtime error. Use
  interpolation `"n=${n}"` or `n.toString()`.
- Only `nil` and `false` are falsy; `0` and `""` are truthy. `&&`/`||`
  return an operand, not a boolean.
- `==` compares arrays by value, and likewise maps, sets, ranges and enum variants. Struct instances compare by
  identity (the same object): `Point(1, 2) == Point(1, 2)` is `false`.
- `<`, `<=`, `>`, `>=` order arrays lexicographically (a prefix is less); the first differing pair must be
  numbers, strings or arrays.
- `a ?? b` yields `a` unless `a` is nil, else `b`; only `nil` triggers the fallback
  (`false ?? x` is `false`). Precedence is between the ternary and `||`:
  `a ?? b || c` is `a ?? (b || c)`, `c ? a ?? b : d` is `c ? (a ?? b) : d`.
- `a?.f` / `a?.m(args)` is nil if `a` is nil (call args aren't evaluated), else the field or
  method call. Not assignable.

**Generators**
- A function (`fn`, function literal, `impl` method) whose own body contains `yield` is a generator.
  Calling it runs nothing and returns a `Generator`; `g.next()` runs to the next `yield` and returns
  its value, or at the end of the body returns the `return` value (nil if none).
- `yield` is an expression that evaluates to nil (`val r = yield 1` gives `r == nil`). The operand is
  optional and, like `return`, ends at the newline: a bare `yield` yields nil.
- A `yield` in a nested function belongs to that function. `yield` outside a function is E0060.
- `next()` on a finished generator, or one already running, is a runtime error; `isDone()` becomes true
  only after the `next()` that runs past the end, so don't test it before the last `next()` expecting true.
- An error thrown inside propagates to the `next()` caller and finishes the generator. `yield` inside
  `try` works.
- `for x in gen` resumes the generator per element and binds only yielded values (the `return` value is
  dropped); `break` leaves it suspended; a finished generator iterates zero times. `print(g)` shows
  `<generator>`.

**Collections**
- `{}` is an empty map; `#{}` is an empty set; `#{1, 2}` is a set literal.
- Set order is unspecified (insertion order until a `remove`, which moves the last element into the gap). Sort first
  (`s.toArray().sorted()`) when a script prints or iterates a set and needs a fixed order; `==` ignores order.
- Map keys (and set elements) can be strings, numbers, booleans, enum variants (payload fields must be valid keys too), arrays, or struct instances (keyed by identity: only the same object matches, whatever its fields hold). An
  array key is compared by value and frozen at insertion: `m[[1, 2]] = 3` then mutating the
  original array doesn't change the stored key, and `m.keys()`/`entries()`/for-in/`Set.toArray()`
  return a fresh array each time. Every element of an array key must itself be a valid key
  (nested arrays are fine); a cyclic array, or any other type (`nil`, maps, sets,
  functions, files, ranges, priority queues), is a runtime error.
- Missing map keys give `nil` (`m["k"]`, `m.get("k")`), not an error.
- Negative indices work on arrays, ranges, and strings (`a[-1]`, `s[-1]` the last character, counting
  from the end). Strings are indexed by character: `s[0]` is the first character, both as one-character
  strings; an out-of-range index is a runtime error. Strings are immutable, so `s[0] = "x"` is a runtime
  error too. `for ch in s` and `s.chars()` iterate the same way.
- A range index slices an array or string and returns a copy, like `slice`/`substring`: `a[1..3]`,
  `s[1..=3]`. Negative bounds count from the end (an inclusive `-1` runs through the last element). Inside the brackets a bound may be omitted: `a[1..]`,
  `a[..2]`, `a[..=2]`, `a[..]`; `..=` needs its end, and `1..` outside an index is a compile error.
  Assigning to a range index is a runtime error.
- Ranges: `1..10` excludes the end, `1..=10` includes it. They're immutable. `r.step(k)` returns an array
  every k-th value; a negative `k` counts down (`(5..0).step(-1)` is `[5, 4, 3, 2, 1]`).

**Sizes and membership use the same names on every collection**

`.size()`, `.contains(x)`, `.isEmpty()` - String, Array, Range, Map, and Set
all use these names (Map checks keys, not values). No property-style
`.length`; everything is a method call.

## Native methods that exist

This is the full list. Anything not here, like `keys` on
arrays, `toFixed`, or `String(x)`, doesn't exist. Add a
helper with `impl Array { fn name(self) { ... } }` if you need one.
The `std/` entries are builtin modules: `use "std/math"` binds `math`,
then call `math.abs(x)`. Exports are values: `val abs = math.abs`, `xs.map(math.abs)`.

- **Global:** `print(a, b, ...)`, `write(a, b, ...)` (print without the newline), `eprint(a, b, ...)` (print to stderr), `exit()` / `exit(code)` (end the program with an Int code from 0 to 255, default 0; `catch` does not see it), `assert(cond)` / `assert(cond, message)` (runtime error unless `cond` is truthy; the message is `assertion failed: <source of cond>`, plus `(left: x, right: y)` for a top-level comparison, and `message` replaces the first part), `assertThrows(f)` / `assertThrows { ... }` (calls `f`, which must take no parameters, so a block can't use `it`; returns what it threw, or the `Error` for a runtime error, as `catch (e)` binds it; raises `assertion failed: expected an error` if `f` returns; `exit` is not caught), `sleep(ms)`, `args` (array of script arguments, strings)
- **String:** `size`, `isEmpty`, `substring(start, end)` (a range index does the same), `replace(old, new)`,
  `split()` (on Unicode whitespace) / `split(sep)`, `trim`, `startsWith` / `startsWith(prefix, from)`, `endsWith`, `indexOf` / `indexOf(sub, from)` (from is a character index, negative counts from the end; use it instead of slicing first),
  `lastIndexOf`, `contains`, `charCodeAt(index)`, `String.fromCharCode(n)`,
  `repeat(n)`, `padStart(len, fill)`, `padEnd(len, fill)`, `chars()`,
  `toUpperCase`, `toLowerCase`, `toInt` / `toInt(radix)`, `toIntOrNil` / `toIntOrNil(radix)` (nil instead of an error on bad text), `toFloat`, `toBool`,
  `lines` (split on `\n`, drops a `\r` before it and one trailing empty line), `ints` (every digit run as an Int; a `-` before it is a sign unless a digit precedes the `-`, so `"2-4"` gives `[2, 4]`), `isDigit`, `isUpper`, `isLower`, `reverse`
- **Number:** `toString` / `toString(radix)` (int only), `toInt`, `toFloat`
- **Boolean:** `toString`
- **Array:** `Array(n, init)`, `push`, `pop`, `removeAt`, `insert(i, x)`, `remove`, `size`, `isEmpty`, `contains`, `sort()` / `sort(cmp)`,
  `reverse`, `sorted()` / `sorted(cmp)`, `reversed`, `concat(other)`, `toSet()`, `toMap()`, `slice(start, end)` (a range index does the same), `join(sep)`, `indexOf`, `sum`, `product`, `min`, `max`,
  `map(fn)`, `filter(fn)`, `reduce(initial, fn)`, `forEach(fn)`, `flatMap(fn)`,
  `find(fn)`, `findIndex(fn)`, `count(fn)`, `some(fn)`, `every(fn)`, `flat()`, `copy()`, `take(n)`, `drop(n)`,
  `combinations(k)`, `permutations()`, `first()`, `last()`, `chunked(n)`, `zip(other)`, `withIndex()`, `sortBy(fn)`,
  `minBy(fn)`, `maxBy(fn)`, `groupBy(fn)`, `tally()`, `takeWhile(fn)`, `dropWhile(fn)`,
  `partition(fn)`, `distinct()`, `scan(initial, fn)`, `windowed(n)`
- **Range:** `size`, `isEmpty`, `contains`, `toArray`, `step(k)` (array; nonzero step, negative counts down, an inclusive range keeps its end), `slice`, `join`,
  `indexOf`, `sum`, `min`, `max`, `map`, `filter`, `reduce`, `forEach`, `flatMap`,
  `take`, `drop`, `first`, `last`, `chunked`, `zip`, `withIndex`, `sortBy`, `minBy`, `maxBy`,
  `groupBy`, `tally`, `takeWhile`, `dropWhile`, `partition`, `distinct`, `scan`, `windowed`
- **Map:** `get`, `contains`, `remove`, `size`, `isEmpty`, `copy()`, `keys`, `values`, `entries`,
  `forEach(fn)`, `map(fn)`, `filter(fn)`, `mapValues(fn)`, `some(fn)`, `every(fn)`
- **Set:** `add`, `remove`, `contains`, `size`, `isEmpty`, `clear`, `copy()`, `union`,
  `intersection`, `difference`, `isSubset`, `toArray`, `map(fn)`, `filter(fn)`, `forEach(fn)`, `some(fn)`, `every(fn)`, `count(fn)`
- **File:** `read`, `readLines`, `write(text)` (creates the file; errors if it exists), `append(text)` (adds to the end; creates the file if missing)
- **PriorityQueue:** `push(priority, value)`, `pop`, `popEntry` (`[priority, value]`), `peek`, `size`, `isEmpty` -
  min-heap where priority must be a number; equal priorities pop in insertion order
- **Deque:** `pushBack(v)`, `pushFront(v)`, `popFront`, `popBack`, `peekFront`, `peekBack`, `rotate(n)`, `size`, `isEmpty` -
  double-ended queue; `rotate(n)` moves n elements from the back to the front (negative: front to back); pops and peeks on an empty deque return nil; prints elements front to back
- **Generator:** `next()` - resumes a generator function until its next yield (returns the yielded value, or the body's return value, nil if none, at the end); error on a finished or running generator. `isDone()` - true once `next()` ran past the end
- **Error:** `Error(message)` - an error value with message and line fields (line is nil until it is thrown) and a `trace()` method; prints as "Error: <message>"
- **std/math:** `math.PI`, `math.E` (constants), `math.abs`, `math.floor`, `math.ceil`, `math.sqrt`, `math.min(...)`, `math.max(...)`,
  `math.div(a, b)`, `math.round`, `math.sign`, `math.gcd(a, b)`, `math.lcm(a, b)`, `math.mod(a, b)`,
  `math.sin`, `math.cos`, `math.tan`, `math.asin`, `math.acos`, `math.atan`, `math.atan2(y, x)`, `math.exp`, `math.log`, `math.log2`, `math.log10` (floats; domain errors give NaN/inf), `math.trunc`
- **std/file:** `file.open(path)` - returns a File; `file.exists(path)` - true for a file or directory; `file.remove(path)` - deletes a file (error if missing or a directory; a symlink is removed, not its target); `file.list(dir)` - Array of entry names sorted by name (error if missing or not a directory); the last three and `File.append` error in the browser build
- **std/stdin:** `stdin.read()`, `stdin.readLines()` - read to EOF; `read()` after EOF returns `""`
- **std/pq:** `pq.new()` - returns a PriorityQueue
- **std/deque:** `deque.new()` - returns a Deque
- **std/time:** `time.millis()` - monotonic milliseconds as an Int, from an arbitrary start; errors in the browser build
- **std/json:** `json.parse(text)` - object to Map (string keys, source order), array to Array, null to nil; an integer literal that fits 64 bits is an Int, any other number a Number; invalid JSON is a runtime error; a number too large for an f64 (`1e400`) is a "number out of range" error with no line/column
  `json.stringify(value)` / `json.stringify(value, indent)` - JSON text, compact or indented by 1 to 16 spaces; nil, Boolean, Int, Number, String, Array and string-keyed Map only (anything else, NaN/infinity, or a self-containing value is a runtime error); a Number with no fraction keeps a decimal point, an Int has none
- **std/random:** `random.seed(n)` (Int; restarts the sequence; the seed lasts for the VM, across REPL and browser lines), `random.int(lo, hi)` (Int from lo up to but excluding hi; Int bounds only, an empty range is an error), `random.float()` (from 0 up to but excluding 1), `random.choice(xs)` (error on an empty array), `random.shuffle(xs)` (in place, returns the same array); unseeded calls seed from the clock, but the browser build errors until `random.seed(n)` is called
- **std/env:** `env.get(name)` - the variable as a String, nil when unset (non-String name, or a value that is not valid Unicode, is an error); `env.vars()` - Map of every variable, skipping non-Unicode ones; both error in the browser build
- **std/log:** written in Neon. `log.debug(m)`, `log.info(m)`, `log.warn(m)`, `log.error(m)` write `[<level>] <m>` to stderr (any value, printed as print does); `log.setLevel(name)` takes `"debug"`, `"info"` (default), `"warn"`, `"error"` or `"off"`, anything else throws an Error; `log.level()` returns the name; the level is shared by every importing module

The source of truth is `src/common/method_registry.rs`; if it disagrees
with this list, trust the registry.

`sort()` sorts in place and returns the same array (not a copy); with no comparator, arrays sort
lexicographically (a prefix first), as do `sortBy`/`minBy`/`maxBy` keys, never erroring on array contents (nested
values use sort's default order); `min()`/`max()` use the `<` ordering and error on incomparable elements. Mixed elements sort numbers, then strings and other objects, then arrays, then booleans/`nil`.
With a comparator, `sort(fn(a, b) { ... })` calls it for pairs of elements: negative
puts `a` first, positive puts `b` first, `0` keeps their order (the sort is
stable). The comparator must return a number.

## Test script format

Scripts in `tests/scripts/` carry their expected stdout inline:

```neon
// Expected:
// 3
// hello

print(1 + 2)
print("hello")
```

A script that ends in a runtime error also needs
`// Expected runtime error: <message>`, matched exactly. Check one with
`cargo test --test neon_scripts -- <name>`.

A script that fails to compile goes in `tests/compile_errors/` (not formatted, may not parse) and has one
`// Expected compile error: <line>:<col> <code> <message>` line per error, in reported order, e.g.
`// Expected compile error: 1:7 E0013 Undefined variable 'x'`. It has no `// Expected:` block. The message is the
stored one, not the CLI rendering.
