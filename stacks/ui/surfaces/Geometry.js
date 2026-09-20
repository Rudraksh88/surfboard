// Rounded-corner/arrow construction ported from surfboard-tooltip.rs.
// Keep the flank budget, shoulder reserve and tip fillet shared by all surfaces.
function outline(w, h, radius, k, inset, arrowHeight, halfWidth, shoulder, tipRadius, arrowX) {
    const l = inset, t = inset, r = Math.max(l, w - inset);
    const b = Math.max(t, h - arrowHeight - inset), tipY = h - inset;
    const rad = Math.max(0, Math.min(radius, (r-l)/2, (b-t)/2));
    const c = rad * k;
    let p = `M ${l+rad} ${t} L ${r-rad} ${t} C ${r-rad+c} ${t} ${r} ${t+rad-c} ${r} ${t+rad}`;
    p += ` L ${r} ${b-rad} C ${r} ${b-rad+c} ${r-rad+c} ${b} ${r-rad} ${b}`;
    if (arrowHeight > 0) {
        const half = Math.max(0, Math.min(halfWidth, (r-l)*0.22));
        const flank = Math.hypot(half, arrowHeight);
        const requested = Math.min(Math.max(0, shoulder), Math.max(0, (r-l)/2-rad-half-2));
        const tip = Math.min(Math.max(0, tipRadius), flank*0.98-Math.min(requested, flank*0.98*0.125));
        const sh = Math.min(requested, flank*0.98-tip);
        const ux = -half/flank, uy = arrowHeight/flank;
        const tc = 4/3*(tip*half/arrowHeight)*Math.tan(Math.atan2(arrowHeight,half)/4);
        const apex = b + Math.max(0, arrowHeight-(flank-half)/arrowHeight*tip);
        const room = Math.max(0, w/2-inset-rad-half-sh-2);
        const x = w/2 + Math.max(-room,Math.min(room,arrowX-w/2));
        const tx = x-ux*tip, ty = tipY-uy*tip;
        p += ` L ${x+half+sh} ${b} C ${x+half+sh/3} ${b} ${x+half+ux*sh/3} ${b+uy*sh/3} ${x+half+ux*sh} ${b+uy*sh}`;
        p += ` L ${tx} ${ty} C ${tx+ux*tc} ${ty+uy*tc} ${x+tc} ${apex} ${x} ${apex}`;
        p += ` C ${x-tc} ${apex} ${2*x-(tx+ux*tc)} ${ty+uy*tc} ${2*x-tx} ${ty}`;
        p += ` L ${x-half-ux*sh} ${b+uy*sh} C ${x-half-ux*sh/3} ${b+uy*sh/3} ${x-half-sh/3} ${b} ${x-half-sh} ${b}`;
    }
    return p + ` L ${l+rad} ${b} C ${l+rad-c} ${b} ${l} ${b-rad+c} ${l} ${b-rad} L ${l} ${t+rad} C ${l} ${t+rad-c} ${l+rad-c} ${t} ${l+rad} ${t} Z`;
}
