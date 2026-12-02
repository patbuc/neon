Write a Neon program with a function `compose(f, g)` returning a function that applies g first, then f. Define
`inc = fn(x) { x + 1 }` and `dbl = fn(x) { x * 2 }`. Print `compose(inc, dbl)(5)` and `compose(dbl, inc)(5)` on two
lines. Then write `applyN(f, n, x)` that applies f to x n times and print `applyN(dbl, 10, 1)` on a third line.

Reply with only the Neon program, no explanation.
