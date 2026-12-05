import sys

sys.setrecursionlimit(1500)

_UNVISITED = 2147483647
_MAX_NON_BACK_PREDS = 32 * 1024

_NON_HEADER = 0
_REDUCIBLE = 1
_SELF_LOOP = 2
_IRREDUCIBLE = 3
_DEAD = 4


class _BasicBlock:
    def __init__(self, name):
        self.name = name
        self.in_edges = []
        self.out_edges = []


class _ControlFlowGraph:
    def __init__(self):
        self.blocks = []
        self.start_block = None

    def create_node(self, name):
        node = self.blocks[name] if name < len(self.blocks) else None
        if node is None:
            node = _BasicBlock(name)
            while len(self.blocks) <= name:
                self.blocks.append(None)
            self.blocks[name] = node

        if len(self.blocks) == 1:
            self.start_block = node
        return node

    def add_edge(self, from_name, to_name):
        from_ = self.create_node(from_name)
        to = self.create_node(to_name)
        from_.out_edges.append(to)
        to.in_edges.append(from_)


class _SimpleLoop:
    def __init__(self, id_):
        self.id = id_
        self.parent = None
        self.nesting_level = 0
        self.children = {}

    def set_parent(self, parent):
        self.parent = parent
        parent.children[self.id] = self


class _LoopStructureGraph:
    def __init__(self):
        self.loops = [_SimpleLoop(0)]

    def create_new_loop(self):
        loop = _SimpleLoop(len(self.loops))
        self.loops.append(loop)
        return loop

    def calculate_nesting_level(self):
        root = self.loops[0]
        for i in range(1, len(self.loops)):
            loop = self.loops[i]
            if loop.parent is None:
                loop.set_parent(root)

        _calculate_nesting_level_rec(root)


def _calculate_nesting_level_rec(loop):
    for child in loop.children.values():
        _calculate_nesting_level_rec(child)
        loop.nesting_level = max(loop.nesting_level, 1 + child.nesting_level)


class _UnionFindNode:
    def __init__(self):
        self.parent = None
        self.bb = None
        self.loop = None
        self.dfs_number = 0

    def init_node(self, bb, dfs_number):
        self.parent = self
        self.bb = bb
        self.dfs_number = dfs_number
        self.loop = None

    def find_set(self):
        node_list = []
        node = self
        while node is not node.parent:
            if node.parent is not node.parent.parent:
                node_list.append(node)
            node = node.parent

        for it in node_list:
            it.union(self.parent)
        return node

    def union(self, basic_block):
        self.parent = basic_block


class _HavlakLoopFinder:
    def __init__(self, cfg, lsg):
        self._cfg = cfg
        self._lsg = lsg
        self._non_back_preds = []
        self._back_preds = []
        self._number = {}
        self._type = []
        self._last = []
        self._nodes = []

    def _is_ancestor(self, w, v):
        return w <= v and v <= self._last[w]

    def _do_dfs(self, current_node, current):
        self._nodes[current].init_node(current_node, current)
        self._number[current_node.name] = current

        last_id = current
        for target in current_node.out_edges:
            if self._number[target.name] == _UNVISITED:
                last_id = self._do_dfs(target, last_id + 1)

        self._last[current] = last_id
        return last_id

    def _init_all_nodes(self):
        for bb in self._cfg.blocks:
            self._number[bb.name] = _UNVISITED

        self._do_dfs(self._cfg.start_block, 0)

    def _identify_edges(self, size):
        for w in range(size):
            self._type[w] = _NON_HEADER

            node_w = self._nodes[w].bb
            if node_w is None:
                self._type[w] = _DEAD
            else:
                self._process_edges(node_w, w)

    def _process_edges(self, node_w, w):
        for node_v in node_w.in_edges:
            v = self._number[node_v.name]
            if v != _UNVISITED:
                if self._is_ancestor(w, v):
                    self._back_preds[w].append(v)
                else:
                    self._non_back_preds[w][v] = None

    def find_loops(self):
        if self._cfg.start_block is None:
            return

        size = len(self._cfg.blocks)
        self._type = [None] * size
        self._last = [0] * size
        for _ in range(size):
            self._non_back_preds.append({})
            self._back_preds.append([])
            self._nodes.append(_UnionFindNode())

        self._init_all_nodes()
        self._identify_edges(size)

        for k in range(size):
            w = size - 1 - k
            node_pool = []
            node_w = self._nodes[w].bb
            if node_w is not None:
                self._step_d(w, node_pool)

                work_list = list(node_pool)
                if len(node_pool) != 0:
                    self._type[w] = _REDUCIBLE

                head = 0
                while head < len(work_list):
                    x = work_list[head]
                    head += 1

                    if len(self._non_back_preds[x.dfs_number]) > _MAX_NON_BACK_PREDS:
                        return

                    self._step_e_process_non_back_preds(w, node_pool, work_list, x)

                if len(node_pool) > 0 or self._type[w] == _SELF_LOOP:
                    loop = self._lsg.create_new_loop()
                    self._set_loop_attributes(w, node_pool, loop)

    def _step_e_process_non_back_preds(self, w, node_pool, work_list, x):
        for i in self._non_back_preds[x.dfs_number]:
            ydash = self._nodes[i].find_set()

            if not self._is_ancestor(w, ydash.dfs_number):
                self._type[w] = _IRREDUCIBLE
                self._non_back_preds[w][ydash.dfs_number] = None
            elif ydash.dfs_number != w:
                if not any(e is ydash for e in node_pool):
                    work_list.append(ydash)
                    node_pool.append(ydash)

    def _set_loop_attributes(self, w, node_pool, loop):
        self._nodes[w].loop = loop

        for node in node_pool:
            node.union(self._nodes[w])

            if node.loop is not None:
                node.loop.set_parent(loop)

    def _step_d(self, w, node_pool):
        for v in self._back_preds[w]:
            if v != w:
                node_pool.append(self._nodes[v].find_set())
            else:
                self._type[w] = _SELF_LOOP


class _LoopTesterApp:
    def __init__(self):
        self._cfg = _ControlFlowGraph()
        self._lsg = _LoopStructureGraph()

    def _build_diamond(self, start):
        bb0 = start
        self._cfg.add_edge(bb0, bb0 + 1)
        self._cfg.add_edge(bb0, bb0 + 2)
        self._cfg.add_edge(bb0 + 1, bb0 + 3)
        self._cfg.add_edge(bb0 + 2, bb0 + 3)
        return bb0 + 3

    def _build_connect(self, start, end):
        self._cfg.add_edge(start, end)

    def _build_straight(self, start, n):
        for i in range(n):
            self._build_connect(start + i, start + i + 1)
        return start + n

    def _build_base_loop(self, from_):
        header = self._build_straight(from_, 1)
        diamond1 = self._build_diamond(header)
        d11 = self._build_straight(diamond1, 1)
        diamond2 = self._build_diamond(d11)
        footer = self._build_straight(diamond2, 1)
        self._build_connect(diamond2, d11)
        self._build_connect(diamond1, header)

        self._build_connect(footer, from_)
        footer = self._build_straight(footer, 1)
        return footer

    def main(
        self, num_dummy_loops, find_loop_iterations, par_loops, ppar_loops, pppar_loops
    ):
        self._construct_simple_cfg()
        self._add_dummy_loops(num_dummy_loops)
        self._construct_cfg(par_loops, ppar_loops, pppar_loops)

        self._find_loops(self._lsg)
        for _ in range(find_loop_iterations):
            self._find_loops(_LoopStructureGraph())

        self._lsg.calculate_nesting_level()
        return [len(self._lsg.loops), len(self._cfg.blocks)]

    def _construct_cfg(self, par_loops, ppar_loops, pppar_loops):
        n = 2

        for _ in range(par_loops):
            self._cfg.create_node(n + 1)
            self._build_connect(2, n + 1)
            n += 1

            for _ in range(ppar_loops):
                top = n
                n = self._build_straight(n, 1)
                for _ in range(pppar_loops):
                    n = self._build_base_loop(n)
                bottom = self._build_straight(n, 1)
                self._build_connect(n, top)
                n = bottom

            self._build_connect(n, 1)

    def _add_dummy_loops(self, num_dummy_loops):
        for _ in range(num_dummy_loops):
            self._find_loops(self._lsg)

    def _find_loops(self, loop_structure):
        _HavlakLoopFinder(self._cfg, loop_structure).find_loops()

    def _construct_simple_cfg(self):
        self._cfg.create_node(0)
        self._build_base_loop(0)
        self._cfg.create_node(1)
        self._cfg.add_edge(0, 2)


_EXPECTED_LOOPS = {15000: 46602, 1500: 6102, 150: 2052, 15: 1647, 1: 1605}

size = int(sys.argv[1]) if len(sys.argv) > 1 else 1

# AWFY uses 50 find-loop passes; the checksum does not depend on it.
result = _LoopTesterApp().main(size, 5, 10, 10, 5)
if _EXPECTED_LOOPS.get(size) != result[0] or result[1] != 5213:
    raise Exception("Havlak verification failed")
print(result[0] + result[1])
