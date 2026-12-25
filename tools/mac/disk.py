# What's on the disk image and where, for dmgbuild.
import os
app = os.environ["APP"]
files = [app]
symlinks = {"Applications": "/Applications"}
icon = os.environ["ICON"]
background = os.environ["BACK"]
format = "ULMO"
window_rect = ((200, 140), (720, 460))
default_view = "icon-view"
show_toolbar = show_sidebar = show_status_bar = show_pathbar = show_tab_view = False
icon_size = 112
text_size = 14
icon_locations = {os.path.basename(app): (190, 255), "Applications": (530, 255)}
