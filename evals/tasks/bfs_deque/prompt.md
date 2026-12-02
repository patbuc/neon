Write a Neon program that does a breadth-first search using the `std/deque` module's deque as the queue. The graph
is an undirected adjacency map: 1 -> [2, 3], 2 -> [1, 4], 3 -> [1, 4], 4 -> [2, 3, 5], 5 -> [4]. Starting from node
1, visit neighbors in the listed order and mark nodes visited when enqueued. Print the visit order (the order nodes
are dequeued) on one line joined by spaces, then print the shortest distance, in edges, from 1 to 5 on a second line.

Reply with only the Neon program, no explanation.
