"""Evaluate the versioned Numerical Toolkit curve formula using the Python standard library."""
import math


def _coordinate(point, scale):
    return [(v - a) / w for v, a, w in zip(point, scale["origin"], scale["width"])]


def _kernel(shape, a, b, lengths):
    kind = shape["kind"]
    if kind == "amplitude":
        return shape["factor"] * _kernel(shape["inner"], a, b, lengths)
    if kind == "rescaled":
        return _kernel(shape["inner"], a, b, [v * shape["scale"] for v in lengths])
    if kind in ("sum", "product"):
        l = _kernel(shape["left"], a, b, lengths)
        r = _kernel(shape["right"], a, b, lengths)
        return l * r if kind == "product" else shape["weight"] * l + (1 - shape["weight"]) * r
    coords = list(zip(a, b, lengths))
    differences = [(x - y) / l for x, y, l in coords]
    d2 = sum(v*v for v in differences)
    if kind == "rbf":
        return math.exp(-0.5 * d2)
    if kind in ("matern12", "matern32", "matern52"):
        nu = {"matern12": 1, "matern32": 3, "matern52": 5}[kind]
        r = math.sqrt(nu * d2)
        if r > 750:
            return 0.0
        return math.exp(-r) * (1 + (r if nu >= 3 else 0) + (r*r/3 if nu == 5 else 0))
    if kind == "rational_quadratic":
        alpha = shape["alpha"]
        return (1 + d2 / (2 * alpha)) ** (-alpha)
    if kind == "periodic":
        return math.exp(-2 * sum((math.sin(math.pi * (x-y) / shape["period"]) / l)**2 for x,y,l in coords))
    if kind == "white_noise":
        return float(a == b)
    dot = sum((x/l) * (y/l) for x,y,l in coords)
    if kind == "linear":
        return dot
    if kind == "polynomial":
        return (shape["bias"] + dot) ** shape["degree"]
    raise ValueError(f"Unknown covariance {kind!r}")


def _mean(model, point):
    kind = model["kind"]
    if kind == "sum":
        return model["left_weight"] * _mean(model["left"], point) + model["right_weight"] * _mean(model["right"], point)
    scale = model["scale"]
    x = _coordinate(point, scale)
    if kind == "local":
        z = x[model["axis"]] - model["cut"]
        half = model["half_width"]
        t = min(1., max(0., .5 + z/(2*half))) if half else float(z > 0)
        w = t*t*(3-2*t)
        if w == 0 or w == 1:
            return _mean(model["left" if w == 0 else "right"], point)
        return (1-w)*_mean(model["left"], point) + w*_mean(model["right"], point)
    if kind != "gp":
        raise ValueError(f"Unknown posterior {kind!r}")
    basis = [1.]
    if model["trend"] != "constant":
        basis.extend(x)
    if model["trend"] == "quadratic":
        basis.extend(v*w for i,v in enumerate(x) for w in x[i:])
    mu = sum(b*t for b,t in zip(model["beta"],basis))
    mu += model["signal"] * sum(a*_kernel(model["shape"],x,c,model["lengths"]) for a,c in zip(model["alpha"],model["centers"]))
    return scale["response_mean"] + scale["response_scale"] * mu


def evaluate(model, x):
    """Return one fitted mean. Outside the domain, splines use the endpoint tangent."""
    if model["version"] != 1 or not math.isfinite(x):
        raise ValueError("Invalid curve version or query")
    f = model["formula"]
    kind = f["kind"]
    if kind == "piecewise":
        rows = f["segments"]
        low, high = 0, len(rows) - 1
        while low < high:
            mid = (low + high) // 2
            if rows[mid][1] < x:
                low = mid + 1
            else:
                high = mid
        i = low
        a,b,c0,c1,c2,c3 = rows[i]
        t = (x-a)/(b-a)
        if t < 0:
            y = c0 + c1*t
        elif t > 1:
            y = c0+c1+c2+c3 + (c1+2*c2+3*c3)*(t-1)
        else:
            y = ((c3*t+c2)*t+c1)*t+c0
    elif kind == "gaussian":
        y = _mean(f["posterior"], [x])
    else:
        lo,hi = f["domain"]
        t = 2*((x-lo)/(hi-lo))-1
        if kind == "polynomial":
            y = 0.
            for c in reversed(f["coefficients"]):
                y = y*t+c
        elif kind == "rbf":
            y = sum(a*math.exp(-((t-c)*f["shape"])**2) for a,c in zip(f["coefficients"],f["centers"]))
        else:
            raise ValueError(f"Unknown curve {kind!r}")
    options = model["constraints"]
    if options["log_y"] or options["positive"]:
        y = math.exp(y)
    if options["lower"] is not None:
        y = max(y, options["lower"])
    if options["upper"] is not None:
        y = min(y, options["upper"])
    return y
