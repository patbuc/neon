import sys
from collections import deque


def visit(dist, queue, nxt, wall_key, d):
    if dist[nxt] == -1 and wall_key % 11 != 0:
        dist[nxt] = d
        queue.append(nxt)


def benchmark(n):
    dist = [-1] * (n * n)
    queue = deque()
    dist[0] = 0
    queue.append(0)
    total = 0
    while queue:
        cell = queue.popleft()
        r = cell // n
        c = cell % n
        d = dist[cell]
        total += d
        if r > 0:
            visit(dist, queue, cell - n, (r - 1) * 7 + c * 13, d + 1)
        if r < n - 1:
            visit(dist, queue, cell + n, (r + 1) * 7 + c * 13, d + 1)
        if c > 0:
            visit(dist, queue, cell - 1, r * 7 + (c - 1) * 13, d + 1)
        if c < n - 1:
            visit(dist, queue, cell + 1, r * 7 + (c + 1) * 13, d + 1)
    return total


size = int(sys.argv[1]) if len(sys.argv) > 1 else 20
print(benchmark(size))
