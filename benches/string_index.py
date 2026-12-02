import sys

n = int(sys.argv[1]) if len(sys.argv) > 1 else 200

base = "the quick brown fox jumps over the lazy dog 0123456789 "
text = (base * (n // len(base) + 1))[0:n]

checksum = 0
for i in range(0, n - 4):
    c = text[i]
    t = text[i:i + 4]
    checksum = (checksum * 31 + ord(c) + ord(t[3])) % 1000000007

print(checksum)
