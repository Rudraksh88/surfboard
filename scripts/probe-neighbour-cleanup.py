#!/usr/bin/env python3
"""Compare resting-neighbour alignment and layer reset in an isolated WebKit view.

Build frontend/dist first. Requires Python GI, GTK4, WebKit 6.0, and Pillow.
Opens a temporary window with synthetic icons; does not contact the real dock.
Snapshots are WebKit page-buffer captures, not final compositor screenshots.
"""
import argparse
import functools
import http.server
import json
import pathlib
import threading
import sys
import gi

gi.require_version('Gtk', '4.0')
gi.require_version('WebKit', '6.0')
from gi.repository import Gtk, WebKit, GLib

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--offset', type=int, default=17, help='Cursor offset from row centre in CSS pixels')
parser.add_argument('--output', type=pathlib.Path, default=pathlib.Path('/tmp/surfboard-cleanup-probe'))
args = parser.parse_args()
offset = args.offset
dist = pathlib.Path(__file__).resolve().parents[1] / 'frontend' / 'dist'
if not (dist / 'index.html').exists():
    parser.error('Build frontend/dist with npm run build in frontend first')
out = args.output / str(offset)
out.mkdir(parents=True, exist_ok=True)
class Handler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args): pass
server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), functools.partial(
    Handler, directory=str(dist)))
threading.Thread(target=server.serve_forever, daemon=True).start()
loop = GLib.MainLoop()
completed = False
window = Gtk.Window(title='Surfboard isolated cleanup investigation')
window.set_default_size(1100, 320)
view = WebKit.WebView()
window.set_child(view)

def later(ms, fn):
    def call():
        fn()
        return False
    GLib.timeout_add(ms, call)

def js(script, done=lambda value: None):
    def result(webview, task, *_):
        try:
            value = webview.evaluate_javascript_finish(task)
            done(value.to_string() if value else '')
        except Exception as error:
            print('ERROR', error, flush=True)
            loop.quit()
    view.evaluate_javascript(script, -1, None, None, None, result, None)

def capture(name, done):
    def ready(webview, task, *_):
        texture = webview.get_snapshot_finish(task)
        texture.save_to_png(str(out / (name + '.png')))
        js('JSON.stringify(probeState())', lambda result: record(name, result, done))
    view.get_snapshot(WebKit.SnapshotRegion.VISIBLE, WebKit.SnapshotOptions.NONE, None, ready, None)

def record(name, result, done):
    (out / (name + '.json')).write_text(result)
    data = json.loads(result)
    print(name, 'magnifying=', data['magnifying'], 'resting neighbours=',
          sum(icon['resting'] for icon in data['icons']), flush=True)
    done()

seed = r'''
for (const type of ['mousemove', 'mouseenter', 'mouseleave', 'pointermove', 'pointerenter', 'pointerleave']) window.addEventListener(type, e => e.stopImmediatePropagation(), true);
const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128"><rect x="4" y="4" width="120" height="120" rx="24" fill="#17477c"/><g stroke="white" fill="none" stroke-width="2"><circle cx="64" cy="64" r="46"/><circle cx="64" cy="64" r="36"/><path d="M24 96L104 32M24 80L96 24M32 104L104 48M32 32H96V96H32Z"/></g></svg>`;
const icon = 'data:image/svg+xml,' + encodeURIComponent(svg);
__dock.setOutputScale(OUTPUT_SCALE);
__dock.setPins(Array.from({length:11}, (_,i)=>({id:'probe'+i,kind:'app',app_id:'probe'+i,name:'Probe '+i,icon,launch_timeout_ms:15000})));
window.probeNodes = () => [...document.querySelectorAll('canvas.ico')];
window.probeState = () => ({dpr:devicePixelRatio, magnifying:document.querySelector('.dock').classList.contains('magnifying'), icons:probeNodes().map((n,i)=>{
 const r=n.getBoundingClientRect(), b=n.closest('.icon'), s=getComputedStyle(b);
 return {i, resting:b.classList.contains('resting-raster'), px:n.width, x:r.x, bottom:r.bottom, width:r.width, size:s.getPropertyValue('--icon-size'), tx:s.getPropertyValue('--tx'), phaseX:Math.abs(r.left*devicePixelRatio-Math.round(r.left*devicePixelRatio)), phaseY:Math.abs(r.bottom*devicePixelRatio-Math.round(r.bottom*devicePixelRatio)), snapX:n.style.getPropertyValue('--snap-x'),snapY:n.style.getPropertyValue('--snap-y')};
})});
window.probeRest = () => probeNodes().filter(n=>n.closest('.icon').classList.contains('resting-raster') && Math.abs(n.getBoundingClientRect().width-50)<0.01);
window.probeAlign = () => {
 const nodes=probeRest();
 window.originalStyles=nodes.map(n=>[n,n.getAttribute('style')]);
 const seen=nodes.map(n=>({n,r:n.getBoundingClientRect(),sx:parseFloat(n.style.getPropertyValue('--snap-x'))||0,sy:parseFloat(n.style.getPropertyValue('--snap-y'))||0}));
 for(const {n,r,sx,sy} of seen){
  const bx=(r.left-sx)*devicePixelRatio, by=(r.bottom-sy)*devicePixelRatio;
  n.style.setProperty('--snap-x',((Math.round(bx)-bx)/devicePixelRatio)+'px');
  n.style.setProperty('--snap-y',((Math.round(by)-by)/devicePixelRatio)+'px');
 }
};
window.probeRestore = () => {for(const [n,style] of originalStyles){ if(style===null)n.removeAttribute('style');else n.setAttribute('style',style); }};
window.probeRelayer = () => {
 const copies=probeRest().map(n=>{const c=document.createElement('canvas');c.width=n.width;c.height=n.height;c.getContext('2d').drawImage(n,0,0);return [n,c];});
 for(const [n] of copies)n.style.display='none';
 void document.body.offsetWidth;
 for(const [n,c] of copies){n.style.display='';n.getContext('2d').clearRect(0,0,n.width,n.height);n.getContext('2d').drawImage(c,0,0);}
};
'''

def finish():
    window.close()
    loop.quit()

def success():
    global completed
    completed = True
    finish()

def relayer():
    js('probeRelayer()', lambda _: later(250, lambda: capture('relayer', success)))
def restore():
    js('probeRestore()', lambda _: later(250, lambda: capture('restored', relayer)))
def align():
    js('probeAlign()', lambda _: later(250, lambda: capture('aligned', restore)))
def hold():
    js(f'__dock.seedPointer(innerWidth/2+{offset},innerHeight-25)', lambda _: later(1800, lambda:
       capture('held', lambda: later(400, lambda: capture('held-repeat', align)))))
def sweep(index=0):
    if index >= 11:
        hold()
        return
    x = (index - 5) * 70
    js(f'__dock.seedPointer(innerWidth/2+{x},innerHeight-25)', lambda _: later(180, lambda: sweep(index+1)))

def fresh_hold():
    js(f'__dock.seedPointer(innerWidth/2+{offset},innerHeight-25)', lambda _: later(1800, lambda: capture('fresh-held', sweep)))

def start():
    surface = window.get_surface()
    scale = surface.get_scale() if hasattr(surface, 'get_scale') else surface.get_scale_factor()
    print('surface-scale', scale, flush=True)
    js(seed.replace('OUTPUT_SCALE', str(scale)) + '; true;', lambda _: later(4500, lambda: capture('rest', fresh_hold)))

def loaded(webview, event):
    if event == WebKit.LoadEvent.FINISHED:
        later(300, start)
view.connect('load-changed', loaded)
window.present()
view.load_uri(f'http://127.0.0.1:{server.server_port}/')
later(30000, finish)
loop.run()
server.shutdown()
if not completed:
    sys.exit('Probe failed or timed out; captures are incomplete')

from PIL import Image, ImageChops, ImageStat

def difference(a, b):
    diff = ImageChops.difference(a.convert('RGB'), b.convert('RGB'))
    return {'mean_absolute_channel_error': sum(ImageStat.Stat(diff).mean) / 3,
            'max_channel_error': max(bounds[1] for bounds in diff.getextrema())}

def state(name):
    return json.loads((out / (name + '.json')).read_text())

def screenshot(name):
    return Image.open(out / (name + '.png'))

report = {'offset_css_px': offset, 'dpr': state('held')['dpr'], 'comparisons': {}}
for a, b in [('fresh-held', 'held'), ('held', 'held-repeat'), ('held', 'aligned'),
             ('held', 'restored'), ('restored', 'relayer')]:
    report['comparisons'][a + ' vs ' + b] = difference(screenshot(a), screenshot(b))
report['resting_neighbour_phase_device_px'] = [
    {'index': icon['i'], 'x': icon['phaseX'], 'y': icon['phaseY']}
    for icon in state('held')['icons'] if icon['resting']]
# Matching pose is required before interpreting the pre/post-sweep comparison.
report['fresh_and_swept_geometry_match'] = all(
    a['size'] == b['size'] and a['tx'] == b['tx']
    for a, b in zip(state('fresh-held')['icons'], state('held')['icons']))
(out / 'summary.json').write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps(report, indent=2), flush=True)
