Write a Neon program with a function `makeCounter(start)` that returns a closure; each call of the closure returns
the current count and then increments it (the first call returns `start`). Create two independent counters,
`a = makeCounter(0)` and `b = makeCounter(100)`. Then print, one per line, the results of calling in this order:
a(), a(), b(), a(), b().

Reply with only the Neon program, no explanation.
