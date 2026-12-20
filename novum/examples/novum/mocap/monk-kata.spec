# The Monk's kata from motion capture (tools/mocap.py kata): FILE mirror face out:src,... (seconds).
# Made with LEAN=0.4 (trunk kept 40% of its tilt: the folk head is too big for a leaning spine):
#   LEAN=0.4 MOCAP_DATA=<cmu-mocap>/data python3 -I tools/mocap.py kata examples/novum/mocap/monk-kata.spec examples/novum/mocap/monk-kata.txt 4.8 20 female
# Beats kept where the game's effects expect them: off the ground 1.0 s, down 2.25 s (Flying Leap), the punch
# lands 2.3 s (Burning Fist), shadow gathers 3.0 to 4.1 s and the kick lets it go at 4.1 s (Death Strike).
# Each strike: a held wind-up, the blow over two frames, a held impact, a quick recovery.
# Flying Leap: CMU 88_06 "jump and spin kick": a slow sink, then the jump stretched into a float
088/88_06.bvh 0 auto 0:0.27,0.8:0.40,1.0:0.47,1.3:0.55,1.9:0.70,2.25:0.87,2.35:0.90
# Burning Fist: CMU 135_09 "Oizuki" (stepping lunge punch, karate)
135/135_09.bvh 0 auto 2.1:2.25,2.25:2.42,2.32:2.52,2.55:2.60,3.1:2.95
# Death Strike: CMU 135_04 "Front Kick", mirrored (left leg: she ends the punch right foot forward)
135/135_04.bvh 1 auto 2.95:2.60,3.6:2.90,3.95:2.97,4.05:3.12,4.1:3.15,4.3:3.16,4.45:3.30,4.6:3.45,4.8:3.62
