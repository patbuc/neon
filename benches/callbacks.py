import sys
from functools import cmp_to_key, reduce

n = int(sys.argv[1]) if len(sys.argv) > 1 else 300

arr = []
i = 0
while i < n:
    arr.append((i * 7919 + 13) % 10007)
    i = i + 1


def compare(a, b):
    ka = a % 100
    kb = b % 100
    if ka != kb:
        return ka - kb
    return a - b


checksum = 0
round_no = 0
while round_no < 5:
    shift = round_no
    mapped = list(map(lambda x: (x * 3 + shift) % 10007, arr))
    kept = list(filter(lambda x: x % 3 != 0, mapped))
    total = reduce(lambda acc, x: (acc + x) % 1000000007, kept, 0)
    ordered = sorted(kept, key=cmp_to_key(compare))
    checksum = (checksum + total + ordered[0] * 3 + ordered[len(ordered) // 2] * 5 + ordered[-1] * 7) % 1000000007
    round_no = round_no + 1

print(checksum)
