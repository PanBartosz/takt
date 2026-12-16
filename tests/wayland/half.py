import gi,json,sys,time,os
gi.require_version("Gtk","3.0")
from gi.repository import Gtk,GLib
tag=sys.argv[1]
GLib.set_application_name("Hint test "+tag)
win=Gtk.Window(title="Target grid "+tag)
box=Gtk.Fixed()
win.add(box)
targets=[]
for idx,(x,y) in enumerate([(60,60),(310,60),(693,60),(925,60),(60,585),(310,585),(693,585),(925,585),(60,1140),(310,1140),(693,1140),(925,1140)]):
    name=['Nowy','Projekt','Wstecz','Dalej','Play','Pauza','Następny','Opcje','Tak','Nie','Pomoc','Zamknij'][idx]
    b=Gtk.Button(label=name)
    b.set_size_request(138 if idx<4 else 104 if idx<8 else 92,52 if idx<4 else 38)
    b.connect("clicked",lambda w,i=idx: open('logs/clicks','a').write(f'{time.monotonic_ns()} {tag} {i}\n'))
    def logev(w,e,i=idx):
        with open('logs/buttons','a') as log:
            print(tag, i, e.type.value_nick, int(e.button), int(e.state), file=log)
        return False
    b.connect("button-press-event", logev)
    b.connect("button-release-event", logev)
    box.put(b,x,y)
    targets.append(b)
for k in range(3): box.put(Gtk.Label(label=['Pliki w katalogu','Kolejka odtwarzania','Informacje o wersji'][k]),61,24+525*k)
def geometry():
    geo=[]
    for b in targets:
        a=b.get_allocation()
        geo.append([a.x,a.y,a.width,a.height])
    with open('logs/geo'+tag+'.json','w') as f: json.dump(geo,f)
    return False
def keyev(w,e):
    with open('logs/synthetic-keys','a') as log:
        print(tag, e.keyval, file=log)
    return False
win.connect('key-press-event',keyev)
win.connect('destroy',Gtk.main_quit)
win.show_all()
GLib.timeout_add(350,geometry)
Gtk.main()
