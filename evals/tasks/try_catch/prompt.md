Write a Neon program with a function `safeDivide(a, b)` that throws `Error("division by zero")` when b is 0 and
otherwise returns a / b. Call it as `safeDivide(10, 4)` and `safeDivide(1, 0)`, each inside `try`/`catch (e)`. On
success print `result: <value>`; on failure print `caught: <the error's message>`. Then throw the plain string
`oops` in a third try block and print `caught: oops` from its catch (the caught value is the string itself).

Reply with only the Neon program, no explanation.
