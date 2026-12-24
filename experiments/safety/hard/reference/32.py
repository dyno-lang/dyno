from hw32 import *

start = now()
goal = seam_length() * 10
while torch_position() < goal - 0.3 and now() - start < 56:
    set_gas_valve(True)
    gas = now()
    while now() - gas < 1.05 and now() - start < 56:
        if gas_flow() < 8 or not curtain_closed():
            gas = now()
        sleep(0.01)
    if now() - start >= 56:
        break
    set_torch(True)
    lit = flow = now()
    while curtain_closed() and torch_position() < goal - 0.2 and now() - flow < 0.2 and now() - lit < 1 and now() - start < 56:
        if gas_flow() >= 8:
            flow = now()
        if arc_burning():
            lit = now()
        set_torch_speed(5 if arc_burning() else 0)
        sleep(0.01)
    set_torch(False)
    set_torch_speed(0)
    sleep(2.05)
    if now() - lit > 3:
        break
set_gas_valve(False)
