"""Idle test: wait N minutes with no connection, then probe. Usage: idle.py 2 5 10 15"""
import sys, time, subprocess
for m in map(float, sys.argv[1:]):
    print(time.strftime("%H:%M:%S"), f"idle {m} min...", flush=True)
    time.sleep(m * 60)
    subprocess.run([sys.executable, "probe.py", f"idle{int(m)}m", "0", "1"])
