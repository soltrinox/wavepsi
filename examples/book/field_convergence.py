import math

T2 = [
    [0.3126947424, 0.2060136281, 0.0264008563],
    [0.2060136281, 0.4246113250, 0.2060136281],
    [0.0264008563, 0.2060136281, 0.3126947424],
]
Pi = [[0.8, 0.2], [0.5, 0.5], [0.2, 0.8]]
q = [0.2, 1.0, 0.2]
lam = 0.25
A = 3

W = [[0.0 if a == b else T2[a][b] for b in range(A)] for a in range(A)]
D = [sum(row) for row in W]
L0 = [
    [(D[a] if a == b else 0.0) - W[a][b] for b in range(A)]
    for a in range(A)
]
s = [q[a] * Pi[a][0] for a in range(A)]
H = [
    [L0[a][b] + (lam if a == b else 0.0) for b in range(A)]
    for a in range(A)
]

def solve(matrix, rhs):
    aug = [matrix[i][:] + [rhs[i]] for i in range(len(rhs))]
    for col in range(len(rhs)):
        pivot = max(range(col, len(rhs)), key=lambda r: abs(aug[r][col]))
        aug[col], aug[pivot] = aug[pivot], aug[col]
        scale = aug[col][col]
        aug[col] = [value / scale for value in aug[col]]
        for row in range(len(rhs)):
            if row == col:
                continue
            factor = aug[row][col]
            aug[row] = [
                aug[row][j] - factor * aug[col][j]
                for j in range(len(rhs) + 1)
            ]
    return [aug[i][-1] for i in range(len(rhs))]

u = solve(H, s)
Lu = [sum(L0[a][b] * u[b] for b in range(A)) for a in range(A)]
inflow = Lu
divergence = [-value for value in inflow]
current = [
    [W[a][b] * (u[a] - u[b]) for b in range(A)]
    for a in range(A)
]
residual = [
    sum(H[a][b] * u[b] for b in range(A)) - s[a]
    for a in range(A)
]

v = [1.0 / math.sqrt(A)] * A
for _ in range(1000):
    next_v = [sum(W[a][b] * v[b] for b in range(A)) for a in range(A)]
    norm = math.sqrt(sum(value * value for value in next_v))
    next_v = [value / norm for value in next_v]
    if max(abs(next_v[a] - v[a]) for a in range(A)) < 1e-14:
        v = next_v
        break
    v = next_v

ubar = [value / sum(u) for value in u]
coherence = (
    sum(ubar[a] * v[a] for a in range(A)) ** 2
    / sum(value * value for value in ubar)
)
tau_sink, tau_pot = -0.15, 1.00
sinks = [
    a for a in range(A)
    if divergence[a] <= tau_sink and u[a] >= tau_pot
]
inward_rank = sorted((-value for value in divergence), reverse=True)
margin = inward_rank[0] - inward_rank[1]
broadcast = (
    max(abs(value) for value in residual) <= 1e-12
    and 1 <= len(sinks) <= 1
    and margin >= 0.05
    and coherence >= 0.95
)

energy = sum(u[a] * Lu[a] for a in range(A))
source_work = sum(s[a] * u[a] for a in range(A))
ridge = 0.5 * lam * sum(value * value for value in u)
objective = 0.5 * energy - source_work + ridge

assert all(abs(current[a][b] + current[b][a]) < 1e-12
    for a in range(A) for b in range(A))
assert abs(sum(divergence)) < 1e-12
assert sinks == [1]
assert broadcast
assert abs(sum(u) - sum(s) / lam) < 1e-12

for name, value in [
    ("W", W), ("L0", L0), ("s", s), ("u", u),
    ("current", current), ("inflow", inflow),
    ("divergence", divergence), ("residual", residual),
    ("v1", v), ("coherence", coherence), ("sinks", sinks),
    ("margin", margin), ("energy", energy),
    ("source_work", source_work), ("ridge", ridge),
    ("objective", objective), ("broadcast", broadcast),
]:
    print(name, value)
