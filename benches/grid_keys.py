import sys

n = int(sys.argv[1]) if len(sys.argv) > 1 else 20

cells = set()
values = {}
for x in range(n):
    for y in range(n):
        cells.add((x, y))
        values[(x, y)] = x * n + y

checksum = 0
for x in range(n):
    for y in range(n):
        if (x, y - 1) in cells:
            checksum += 1
        checksum = (checksum * 31 + values.get((x, y - 1), 0)) % 1000000007

print(checksum)
