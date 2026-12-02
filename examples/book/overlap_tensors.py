import math

x = [0.0, 0.5, 1.0, 1.5, 2.0]
centers = [0.0, 1.0, 2.0]
rho = [0.2] * 5
sigma, tau = 0.6, 0.5
Pi = [[0.8, 0.2], [0.5, 0.5], [0.2, 0.8]]
F = [
    [1.0, 0.0, 0.0],
    [0.8, 0.2, 0.0],
    [0.2, 0.8, 0.2],
    [0.0, 0.2, 0.8],
    [0.0, 0.0, 1.0],
]
N, A, K, m = 5, 3, 2, 3

M = [
    [math.exp(-((xi - ca) ** 2) / (2 * sigma**2)) for ca in centers]
    for xi in x
]
T2 = [
    [sum(rho[i] * M[i][a] * M[i][b] for i in range(N)) for b in range(A)]
    for a in range(A)
]
T3_ABC = sum(rho[i] * M[i][0] * M[i][1] * M[i][2] for i in range(N))
Theta = [
    [sum(M[i][a] * Pi[a][k] for a in range(A)) for k in range(K)]
    for i in range(N)
]
routes = [
    [
        [
            [M[i][a] * T2[a][b] * Pi[b][k] for k in range(K)]
            for b in range(A)
        ]
        for a in range(A)
    ]
    for i in range(N)
]
Theta_pair = [
    [
        sum(routes[i][a][b][k] for a in range(A) for b in range(A))
        for k in range(K)
    ]
    for i in range(N)
]

H = [[M[i][a] if M[i][a] >= tau else 0.0 for a in range(A)] for i in range(N)]
assert all(sum(row) > 0.0 for row in H)
Phi = [[value / sum(row) for value in row] for row in H]
w = [sum(rho[i] * Phi[i][a] for i in range(N)) for a in range(A)]
F_bubble = [
    [
        sum(rho[i] * Phi[i][a] * F[i][d] for i in range(N)) / w[a]
        for d in range(m)
    ]
    for a in range(A)
]
class_den = [sum(Pi[a][k] * w[a] for a in range(A)) for k in range(K)]
F_class = [
    [
        sum(Pi[a][k] * w[a] * F_bubble[a][d] for a in range(A))
        / class_den[k]
        for d in range(m)
    ]
    for k in range(K)
]

W = [
    [
        sum(Phi[i][a] * Phi[j][a] for a in range(A)) if i!= j else 0.0
        for j in range(N)
    ]
    for i in range(N)
]
clusters = [[0, 1, 2], [3, 4]]
cluster_results = []
for C in clusters:
    centrality = [sum(W[i][j] for i in C) for j in C]
    denom = sum(centrality)
    facet = [
        sum(centrality[p] * F[j][d] for p, j in enumerate(C)) / denom
        for d in range(m)
    ]
    signature = sorted(range(m), key=lambda d: (-facet[d], d))[:2]
    cluster_results.append((centrality, facet, signature))

pair_candidates = [
    (T2[a][b], a, b) for a in range(A) for b in range(a + 1, A)
    if T2[a][b] >= 0.03
]
retained_pairs = {(a, b) for _, a, b in sorted(pair_candidates, reverse=True)[:2]}
triple_candidate = all(
    pair in retained_pairs for pair in {(0, 1), (0, 2), (1, 2)}
)
stored_triples = [(0, 1, 2)] if triple_candidate and T3_ABC >= 0.02 else []

def r4(values):
    if isinstance(values, (list, tuple)):
        return [r4(value) for value in values]
    return round(values, 4)

assert all(abs(T2[a][b] - T2[b][a]) < 1e-12 for a in range(A) for b in range(A))
assert all(abs(sum(row) - 1.0) < 1e-12 for row in Phi)
assert abs(sum(w) - 1.0) < 1e-12
assert abs(sum(routes[1][a][b][0] for a in range(A) for b in range(A))
    - Theta_pair[1][0]) < 1e-12
assert retained_pairs == {(0, 1), (1, 2)}
assert stored_triples == []
assert r4(T2) == [[0.3127, 0.2060, 0.0264],
    [0.2060, 0.4246, 0.2060],
    [0.0264, 0.2060, 0.3127]]
assert r4(Theta_pair[1][0]) == 0.5571
assert r4(F_class) == [[0.5680, 0.2400, 0.2320],
    [0.2320, 0.2400, 0.5680]]
assert r4(cluster_results[0][1]) == [0.7000, 0.3000, 0.0500]
assert r4(cluster_results[1][1]) == [0.0000, 0.1000, 0.9000]

for name, value in [
    ("M", M), ("T2", T2), ("T3_ABC", T3_ABC),
    ("Theta", Theta), ("Theta_pair", Theta_pair),
    ("Phi", Phi), ("w", w), ("F_bubble", F_bubble),
    ("class_den", class_den), ("F_class", F_class), ("W", W),
    ("cluster_results", cluster_results),
    ("retained_pairs", sorted(retained_pairs)),
    ("stored_triples", stored_triples),
]:
    print(name, r4(value) if isinstance(value, list) else round(value, 4))
