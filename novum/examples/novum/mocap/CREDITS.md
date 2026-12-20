# Motion capture credits

Clips in this folder are retargeted onto the nOvum folk skeleton by `tools/mocap.py`.

| Clip | Source | Take | Cut |
| --- | --- | --- | --- |
| front-kick.txt | CMU Graphics Lab Motion Capture Database, subject 135 (martial arts / karate) | 135_04 "Front Kick" | 2.6 s to 3.7 s retimed to 1.35 s (held chamber, 2-frame strike, 200 ms held impact), 20 fps |
| front-kick-left.txt | the same, mirrored | 135_04 | as above |
| monk-kata.txt (the Monk's kata in the game, 4.8 s at 20 fps; see monk-kata.spec) | CMU subject 88 (acrobatics); subject 135 (karate) | 88_06 "jump and spin kick"; 135_09 "Oizuki" (stepping lunge punch); 135_04 "Front Kick", mirrored | retimed to the game's beats, trunk kept to 40% of its lean |

**CMU Graphics Lab Motion Capture Database**, http://mocap.cs.cmu.edu. "This data is free for use in research and
commercial projects worldwide." Acknowledgement requested: "The data used in this project was obtained from
mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217."

**BVH conversion** by Bruce Hahne (cgspeed.com), who "place[s] no additional restrictions on the use of this
particular BVH conversion"; read from the mirror at https://github.com/una-dinosauria/cmu-mocap.

Other takes there worth retargeting next: 135_01 Bassai, 135_02/03 Empi and 135_06 Heian Shodan (whole karate kata),
135_07 Mawashigeri (round kick), 135_09 Oizuki (lunge punch), 135_10 Shutouke (knife-hand block), 135_11 Yokogeri
(side kick); subject 144 (a woman: punch sequences, blocks, spin reaches, front kicks, lunges, cartwheels);
02_07 to 02_09 swordplay; 12_04 tai chi (the Black Mage's gathering); 88_06 and 90_05 to 07 jump and spin kicks.
