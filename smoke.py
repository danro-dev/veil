"""Render the real dock briefly and save only its surface for visual review."""
from PySide6.QtCore import QTimer
from main import QApplication, Dock

app = QApplication([])
dock = Dock(app)
dock.root.show()
QTimer.singleShot(850, app.quit)
app.exec()
image = dock.root.grabWindow()
assert not image.isNull() and image.save("preview.png")
assert all(not dock.icons.images[row["icon"]].isNull() for row in dock.rows)
print(image.size(), dock.root.geometry(), len(dock.rows), "apps")
area = dock.screen.availableGeometry()
assert abs(area.center().x() - dock.root.geometry().center().x()) <= 1
