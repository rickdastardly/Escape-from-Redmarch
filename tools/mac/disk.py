# What's on the disk image and where, for dmgbuild.
import os
app = os.environ["APP"]
files = [app]
symlinks = {"Applications": "/Applications"}
icon = os.environ["ICON"]
background = os.environ["BACK"]
format = "ULMO"
# How big it is while it's being filled (it's shrunk to fit after). dmgbuild's own guess comes out too small for a
# game this size, and then it leaves out what doesn't fit and carries on.
size = "%dm" % (sum(os.lstat(os.path.join(d, f)).st_size + 4096 for d, _, fs in os.walk(app) for f in fs) * 5 // 4 // 2**20 + 256)
window_rect = ((200, 140), (720, 460))
default_view = "icon-view"
show_toolbar = show_sidebar = show_status_bar = show_pathbar = show_tab_view = False
icon_size = 112
text_size = 14
icon_locations = {os.path.basename(app): (190, 255), "Applications": (530, 255)}
