"""Pace each GPU worker independently between complete batches."""
import time


def paced_batches(percent, stop, deadline=None):
    if type(percent) is not int or not 1 <= percent <= 100:
        raise ValueError("GPU workload must be 1–100%")
    idle_ratio = (100 - percent) / percent
    next_start = time.perf_counter()
    while not stop.is_set():
        started = time.perf_counter()
        if deadline is not None and started >= deadline:
            return
        yield
        if idle_ratio:
            finished = time.perf_counter()
            # Carry timer overshoot into the next batch on coarse Windows timers.
            cycle = (finished - started) * (1 + idle_ratio)
            next_start = max(next_start, started - cycle) + cycle
            delay = next_start - finished
            if deadline is not None:
                delay = min(delay, deadline - finished)
            if delay > 0:
                stop.wait(delay)
