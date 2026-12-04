import sys


class _Vector:
    def __init__(self):
        self._items = []
        self._first_idx = 0

    def append(self, elem):
        self._items.append(elem)

    def is_empty(self):
        return self._first_idx == len(self._items)

    def for_each(self, fn):
        for i in range(self._first_idx, len(self._items)):
            fn(self._items[i])

    def has_some(self, fn):
        for i in range(self._first_idx, len(self._items)):
            if fn(self._items[i]):
                return True
        return False

    def at(self, idx):
        return self._items[idx]

    def remove_first(self):
        if self.is_empty():
            return None
        self._first_idx += 1
        return self._items[self._first_idx - 1]

    def remove(self, obj):
        kept = []
        found = False
        for i in range(self._first_idx, len(self._items)):
            it = self._items[i]
            if it is obj:
                found = True
            else:
                kept.append(it)

        self._items = kept
        self._first_idx = 0
        return found

    def sort(self, comparator):
        if self._first_idx < len(self._items):
            self._sort(self._first_idx, len(self._items) - 1, comparator)

    def _sort(self, i, j, c):
        n = j + 1 - i
        if n <= 1:
            return

        items = self._items
        di = items[i]
        dj = items[j]

        if c(di, dj) > 0:
            items[i], items[j] = dj, di
            di, dj = dj, di

        if n > 2:
            ij = (i + j) // 2
            dij = items[ij]

            if c(di, dij) <= 0:
                if c(dij, dj) > 0:
                    items[j], items[ij] = items[ij], items[j]
                    dij = dj
            else:
                items[i], items[ij] = items[ij], items[i]
                dij = di

            if n > 3:
                k = i
                l = j - 1

                while True:
                    while k <= l and c(dij, items[l]) <= 0:
                        l -= 1

                    k += 1
                    while k <= l and c(items[k], dij) <= 0:
                        k += 1

                    if k > l:
                        break

                    items[k], items[l] = items[l], items[k]

                self._sort(i, l, c)
                self._sort(k, j, c)


def _vector_with(elem):
    v = _Vector()
    v.append(elem)
    return v


class _Plan(_Vector):
    def execute(self):
        self.for_each(lambda c: c.execute())


class _Planner:
    def __init__(self):
        self._current_mark = 1

    def incremental_add(self, c):
        mark = self._new_mark()
        overridden = c.satisfy(mark, self)

        while overridden is not None:
            overridden = overridden.satisfy(mark, self)

    def incremental_remove(self, c):
        out = c.get_output()
        c.mark_unsatisfied()
        c.remove_from_graph()

        unsatisfied = self._remove_propagate_from(out)
        unsatisfied.for_each(self.incremental_add)

    def extract_plan_from_constraints(self, constraints):
        sources = _Vector()

        def each(c):
            if c.is_input() and c.is_satisfied():
                sources.append(c)

        constraints.for_each(each)

        return self._make_plan(sources)

    def _make_plan(self, sources):
        mark = self._new_mark()
        plan = _Plan()
        todo = sources

        while not todo.is_empty():
            c = todo.remove_first()

            if c.get_output().mark != mark and c.inputs_known(mark):
                plan.append(c)
                c.get_output().mark = mark
                self._add_constraints_consuming_to(c.get_output(), todo)
        return plan

    def propagate_from(self, v):
        todo = _Vector()
        self._add_constraints_consuming_to(v, todo)

        while not todo.is_empty():
            c = todo.remove_first()
            c.execute()
            self._add_constraints_consuming_to(c.get_output(), todo)

    @staticmethod
    def _add_constraints_consuming_to(v, coll):
        determining_c = v.determined_by

        def each(c):
            if c is not determining_c and c.is_satisfied():
                coll.append(c)

        v.constraints.for_each(each)

    def add_propagate(self, c, mark):
        todo = _vector_with(c)

        while not todo.is_empty():
            d = todo.remove_first()

            if d.get_output().mark == mark:
                self.incremental_remove(c)
                return False

            d.recalculate()
            self._add_constraints_consuming_to(d.get_output(), todo)

        return True

    def change(self, var, new_value):
        edit_c = _EditConstraint(var, _PREFERRED, self)

        edit_v = _vector_with(edit_c)
        plan = self.extract_plan_from_constraints(edit_v)
        for _ in range(10):
            var.value = new_value
            plan.execute()

        edit_c.destroy_constraint(self)

    @staticmethod
    def _constraints_consuming(v, fn):
        determining_c = v.determined_by

        def each(c):
            if c is not determining_c and c.is_satisfied():
                fn(c)

        v.constraints.for_each(each)

    def _new_mark(self):
        self._current_mark += 1
        return self._current_mark

    def _remove_propagate_from(self, out):
        unsatisfied = _Vector()

        out.determined_by = None
        out.walk_strength = _absolute_weakest
        out.stay = True

        todo = _vector_with(out)

        while not todo.is_empty():
            v = todo.remove_first()

            def each(c):
                if not c.is_satisfied():
                    unsatisfied.append(c)

            v.constraints.for_each(each)

            def recalc(c):
                c.recalculate()
                todo.append(c.get_output())

            self._constraints_consuming(v, recalc)

        def comp(c1, c2):
            return -1 if c1.strength.stronger(c2.strength) else 1

        unsatisfied.sort(comp)
        return unsatisfied

    @staticmethod
    def chain_test(n):
        planner = _Planner()
        variables = [None] * (n + 1)
        for i in range(n + 1):
            variables[i] = _Variable()

        for i in range(n):
            v1 = variables[i]
            v2 = variables[i + 1]
            _EqualityConstraint(v1, v2, _REQUIRED, planner)

        _StayConstraint(variables[n], _STRONG_DEFAULT, planner)
        edit_c = _EditConstraint(variables[0], _PREFERRED, planner)

        edit_v = _vector_with(edit_c)
        plan = planner.extract_plan_from_constraints(edit_v)
        for i in range(100):
            variables[0].value = i
            plan.execute()
            if variables[n].value != i:
                raise Exception("Chain test failed!")

        edit_c.destroy_constraint(planner)

    @staticmethod
    def projection_test(n):
        planner = _Planner()

        dests = _Vector()

        scale = _Variable(10)
        offset = _Variable(1000)

        src = None
        dst = None
        for i in range(1, n + 1):
            src = _Variable(i)
            dst = _Variable(i)
            dests.append(dst)
            _StayConstraint(src, _DEFAULT, planner)
            _ScaleConstraint(src, scale, offset, dst, _REQUIRED, planner)

        planner.change(src, 17)
        if dst.value != 1170:
            raise Exception("Projection test 1 failed!")

        planner.change(dst, 1050)
        if src.value != 5:
            raise Exception("Projection test 2 failed!")

        planner.change(scale, 5)
        for i in range(n - 1):
            if dests.at(i).value != (i + 1) * 5 + 1000:
                raise Exception("Projection test 3 failed!")

        planner.change(offset, 2000)
        for i in range(n - 1):
            if dests.at(i).value != (i + 1) * 5 + 2000:
                raise Exception("Projection test 4 failed!")


class _Sym:
    def __init__(self, hash_):
        self._hash = hash_

    def custom_hash(self):
        return self._hash


_ABSOLUTE_STRONGEST = _Sym(0)
_REQUIRED = _Sym(1)
_STRONG_PREFERRED = _Sym(2)
_PREFERRED = _Sym(3)
_STRONG_DEFAULT = _Sym(4)
_DEFAULT = _Sym(5)
_WEAK_DEFAULT = _Sym(6)
_ABSOLUTE_WEAKEST = _Sym(7)


class _Strength:
    def __init__(self, strength_sym):
        self._symbolic_value = strength_sym
        self.arithmetic_value = _strength_table[strength_sym.custom_hash()]

    def same_as(self, s):
        return self.arithmetic_value == s.arithmetic_value

    def stronger(self, s):
        return self.arithmetic_value < s.arithmetic_value

    def weaker(self, s):
        return self.arithmetic_value > s.arithmetic_value

    def strongest(self, s):
        return s if s.stronger(self) else self

    def weakest(self, s):
        return s if s.weaker(self) else self

    @staticmethod
    def of(strength):
        return _strength_constant[strength.custom_hash()]


def _create_strength_table():
    strength_table = {}
    strength_table[_ABSOLUTE_STRONGEST.custom_hash()] = -10000
    strength_table[_REQUIRED.custom_hash()] = -800
    strength_table[_STRONG_PREFERRED.custom_hash()] = -600
    strength_table[_PREFERRED.custom_hash()] = -400
    strength_table[_STRONG_DEFAULT.custom_hash()] = -200
    strength_table[_DEFAULT.custom_hash()] = 0
    strength_table[_WEAK_DEFAULT.custom_hash()] = 500
    strength_table[_ABSOLUTE_WEAKEST.custom_hash()] = 10000
    return strength_table


def _create_strength_constants():
    strength_constant = {}
    for key in _strength_table:
        strength_constant[key] = _Strength(_Sym(key))
    return strength_constant


_strength_table = _create_strength_table()
_strength_constant = _create_strength_constants()

_absolute_weakest = _Strength.of(_ABSOLUTE_WEAKEST)
_required = _Strength.of(_REQUIRED)


class _Direction:
    FORWARD = 1
    BACKWARD = 2


class _AbstractConstraint:
    def __init__(self, strength):
        self.strength = _Strength.of(strength)

    def is_input(self):
        return False

    def add_constraint(self, planner):
        self.add_to_graph()
        planner.incremental_add(self)

    def destroy_constraint(self, planner):
        if self.is_satisfied():
            planner.incremental_remove(self)

        self.remove_from_graph()

    def inputs_known(self, mark):
        return not self.inputs_has_one(
            lambda v: not (v.mark == mark or v.stay or v.determined_by is None)
        )

    def satisfy(self, mark, planner):
        self.choose_method(mark)

        if self.is_satisfied():

            def each(input_):
                input_.mark = mark

            self.inputs_do(each)

            out = self.get_output()
            overridden = out.determined_by
            if overridden is not None:
                overridden.mark_unsatisfied()

            out.determined_by = self
            if not planner.add_propagate(self, mark):
                raise Exception("Cycle encountered")

            out.mark = mark
        else:
            overridden = None
            if self.strength.same_as(_required):
                raise Exception("Could not satisfy a required constraint")

        return overridden


class _BinaryConstraint(_AbstractConstraint):
    def __init__(self, var1, var2, strength, _planner):
        super().__init__(strength)
        self._v1 = var1
        self._v2 = var2
        self._direction = None

    def is_satisfied(self):
        return self._direction is not None

    def add_to_graph(self):
        self._v1.add_constraint(self)
        self._v2.add_constraint(self)
        self._direction = None

    def remove_from_graph(self):
        if self._v1 is not None:
            self._v1.remove_constraint(self)
        if self._v2 is not None:
            self._v2.remove_constraint(self)
        self._direction = None

    def choose_method(self, mark):
        if self._v1.mark == mark:
            if self._v2.mark != mark and self.strength.stronger(self._v2.walk_strength):
                self._direction = _Direction.FORWARD
                return self._direction

            self._direction = None
            return self._direction

        if self._v2.mark == mark:
            if self._v1.mark != mark and self.strength.stronger(self._v1.walk_strength):
                self._direction = _Direction.BACKWARD
                return self._direction

            self._direction = None
            return self._direction

        if self._v1.walk_strength.weaker(self._v2.walk_strength):
            if self.strength.stronger(self._v1.walk_strength):
                self._direction = _Direction.BACKWARD
                return self._direction

            self._direction = None
            return self._direction

        if self.strength.stronger(self._v2.walk_strength):
            self._direction = _Direction.FORWARD
            return self._direction

        self._direction = None
        return self._direction

    def inputs_do(self, fn):
        if self._direction == _Direction.FORWARD:
            fn(self._v1)
        else:
            fn(self._v2)

    def inputs_has_one(self, fn):
        if self._direction == _Direction.FORWARD:
            return fn(self._v1)

        return fn(self._v2)

    def mark_unsatisfied(self):
        self._direction = None

    def get_output(self):
        return self._v2 if self._direction == _Direction.FORWARD else self._v1

    def recalculate(self):
        if self._direction == _Direction.FORWARD:
            input_ = self._v1
            output = self._v2
        else:
            input_ = self._v2
            output = self._v1

        output.walk_strength = self.strength.weakest(input_.walk_strength)
        output.stay = input_.stay
        if output.stay:
            self.execute()


class _UnaryConstraint(_AbstractConstraint):
    def __init__(self, v, strength, planner):
        super().__init__(strength)
        self._output = v
        self._satisfied = False
        self.add_constraint(planner)

    def is_satisfied(self):
        return self._satisfied

    def add_to_graph(self):
        self._output.add_constraint(self)
        self._satisfied = False

    def remove_from_graph(self):
        if self._output is not None:
            self._output.remove_constraint(self)
        self._satisfied = False

    def choose_method(self, mark):
        self._satisfied = self._output.mark != mark and self.strength.stronger(
            self._output.walk_strength
        )

    def inputs_do(self, fn):
        pass

    def inputs_has_one(self, fn):
        return False

    def mark_unsatisfied(self):
        self._satisfied = False

    def get_output(self):
        return self._output

    def recalculate(self):
        self._output.walk_strength = self.strength
        self._output.stay = not self.is_input()
        if self._output.stay:
            self.execute()


class _EditConstraint(_UnaryConstraint):
    def is_input(self):
        return True

    def execute(self):
        pass


class _EqualityConstraint(_BinaryConstraint):
    def __init__(self, var1, var2, strength, planner):
        super().__init__(var1, var2, strength, planner)
        self.add_constraint(planner)

    def execute(self):
        if self._direction == _Direction.FORWARD:
            self._v2.value = self._v1.value
        else:
            self._v1.value = self._v2.value


class _ScaleConstraint(_BinaryConstraint):
    def __init__(self, src, scale, offset, dest, strength, planner):
        super().__init__(src, dest, strength, planner)
        self._scale = scale
        self._offset = offset
        self.add_constraint(planner)

    def add_to_graph(self):
        self._v1.add_constraint(self)
        self._v2.add_constraint(self)
        self._scale.add_constraint(self)
        self._offset.add_constraint(self)
        self._direction = None

    def remove_from_graph(self):
        if self._v1 is not None:
            self._v1.remove_constraint(self)
        if self._v2 is not None:
            self._v2.remove_constraint(self)
        if self._scale is not None:
            self._scale.remove_constraint(self)
        if self._offset is not None:
            self._offset.remove_constraint(self)
        self._direction = None

    def execute(self):
        if self._direction == _Direction.FORWARD:
            self._v2.value = self._v1.value * self._scale.value + self._offset.value
        else:
            self._v1.value = (self._v2.value - self._offset.value) / self._scale.value

    def inputs_do(self, fn):
        if self._direction == _Direction.FORWARD:
            fn(self._v1)
            fn(self._scale)
            fn(self._offset)
        else:
            fn(self._v2)
            fn(self._scale)
            fn(self._offset)

    def recalculate(self):
        if self._direction == _Direction.FORWARD:
            input_ = self._v1
            output = self._v2
        else:
            output = self._v1
            input_ = self._v2

        output.walk_strength = self.strength.weakest(input_.walk_strength)
        output.stay = input_.stay and self._scale.stay and self._offset.stay
        if output.stay:
            self.execute()


class _StayConstraint(_UnaryConstraint):
    def execute(self):
        pass


class _Variable:
    def __init__(self, value=0):
        self.value = value
        self.constraints = _Vector()
        self.determined_by = None
        self.mark = 0
        self.walk_strength = _absolute_weakest
        self.stay = True

    def add_constraint(self, c):
        self.constraints.append(c)

    def remove_constraint(self, c):
        self.constraints.remove(c)
        if self.determined_by is c:
            self.determined_by = None


def _inner_benchmark_loop(inner_iterations):
    _Planner.chain_test(inner_iterations)
    _Planner.projection_test(inner_iterations)
    return True


size = int(sys.argv[1]) if len(sys.argv) > 1 else 15
if not _inner_benchmark_loop(size):
    raise Exception("DeltaBlue verification failed")
print(1)
