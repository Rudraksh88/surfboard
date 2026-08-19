.pragma library

// One cubic per corner. All paint paths and the compositor region are derived
// from this one segment list so their outlines cannot drift independently.
function segments(width, height, radius, handleFactor, inset) {
    const i = Math.max(0, inset || 0)
    const left = i
    const top = i
    const right = Math.max(left, width - i)
    const bottom = Math.max(top, height - i)
    const w = right - left
    const h = bottom - top
    const r = Math.max(0, Math.min(radius - i, w / 2, h / 2))
    const k = handleFactor * r
    const p = (x, y) => ({ "x": x, "y": y })

    return [
        {
            "p0": p(right - r, top),
            "c1": p(right - r + k, top),
            "c2": p(right, top + r - k),
            "p3": p(right, top + r)
        },
        {
            "p0": p(right, bottom - r),
            "c1": p(right, bottom - r + k),
            "c2": p(right - r + k, bottom),
            "p3": p(right - r, bottom)
        },
        {
            "p0": p(left + r, bottom),
            "c1": p(left + r - k, bottom),
            "c2": p(left, bottom - r + k),
            "p3": p(left, bottom - r)
        },
        {
            "p0": p(left, top + r),
            "c1": p(left, top + r - k),
            "c2": p(left + r - k, top),
            "p3": p(left + r, top)
        }
    ]
}

function svgPath(width, height, radius, handleFactor, inset) {
    const corners = segments(width, height, radius, handleFactor, inset)
    if (corners.length === 0)
        return ""
    const top = Math.max(0, inset || 0)
    let path = "M " + (width / 2) + " " + top
    for (let i = 0; i < corners.length; ++i) {
        const c = corners[i]
        path += " L " + c.p0.x + " " + c.p0.y
        path += " C " + c.c1.x + " " + c.c1.y
              + " " + c.c2.x + " " + c.c2.y
              + " " + c.p3.x + " " + c.p3.y
    }
    return path + " L " + (width / 2) + " " + top + " Z"
}

function flattenedPoints(width, height, radius, handleFactor, inset, count) {
    const corners = segments(width, height, radius, handleFactor, inset)
    const points = []
    const steps = Math.max(1, count || 24)
    for (let corner = 0; corner < corners.length; ++corner) {
        const q = corners[corner]
        for (let i = 0; i <= steps; ++i) {
            const t = i / steps
            const u = 1 - t
            const a = u * u * u
            const b = 3 * u * u * t
            const c = 3 * u * t * t
            const d = t * t * t
            points.push(Qt.point(a * q.p0.x + b * q.c1.x + c * q.c2.x + d * q.p3.x,
                                 a * q.p0.y + b * q.c1.y + c * q.c2.y + d * q.p3.y))
        }
    }
    if (points.length > 0)
        points.push(points[0])
    return points
}
