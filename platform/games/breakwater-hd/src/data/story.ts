import type {
  AchievementEntry,
  AnomalyEntry,
  FieldLogEntry,
  ObjectiveEntry,
  PhotoEntry,
  StoryNode,
} from '../types.js';

export const OBJECTIVES: ObjectiveEntry[] = [
  {
    "id": "ARRIVE_COVE",
    "mapLabel": "Meet at Ferry Cove",
    "location": "ferry_cove"
  },
  {
    "id": "TUNE_SEA_CAVES",
    "mapLabel": "Tune Sea Caves 96.4",
    "location": "sea_caves"
  },
  {
    "id": "CROSS_VIADUCT",
    "mapLabel": "Cross Relay Viaduct",
    "location": "relay_viaduct"
  },
  {
    "id": "FIND_THEO",
    "mapLabel": "Save Theo!",
    "location": "signal_tower",
    "targetSpeaker": "Theo"
  },
  {
    "id": "FIND_NADIA",
    "mapLabel": "Help Nadia!",
    "location": "breakwater_bunker",
    "targetSpeaker": "Nadia"
  },
  {
    "id": "DESCEND_VAULT",
    "mapLabel": "Reach Keepers Vault!",
    "location": "keepers_vault"
  },
  {
    "id": "RELEASE_MERIDIAN",
    "mapLabel": "Free SS Meridian!",
    "location": "keepers_vault"
  }
];

export const STORY_NODES: StoryNode[] = [
  {
    "id": 0,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Last ferry just cleared the point. Only us and the gulls till dawn.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "And two cases of soda we forgot to ice.",
    "choices": [
      {
        "label": "DROP THE ACT, TOBY.",
        "tone": "olive",
        "nextNode": 1,
        "relDelta": [
          -1,
          0,
          0,
          0
        ]
      },
      {
        "label": "WHY THIS COVE?",
        "tone": "slate",
        "nextNode": 2,
        "relDelta": [
          1,
          0,
          0,
          0
        ]
      },
      {
        "label": "GLAD YOU CAME.",
        "tone": "brown",
        "nextNode": 3,
        "relDelta": [
          2,
          1,
          0,
          0
        ]
      }
    ],
    "nextOrSilence": 4,
    "durationSec": 8.83,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      },
      {
        "lineIdx": 1,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 1,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Hey, your mom asked me to watch out for you out here.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Callum was the one who promised we'd come back.",
    "nextOrSilence": 4,
    "durationSec": 6.45,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      },
      {
        "lineIdx": 1,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 2,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Local kids say old Clara Vance used to bounce radio off the cliffs here.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "My granddad swore the whole shore hummed in 1947.",
    "nextOrSilence": 4,
    "durationSec": 8.9,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      },
      {
        "lineIdx": 1,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 3,
    "act": "prologue",
    "speaker": "Toby",
    "line": "New stepbrother duty one: keep firewood dry. Bar's low, Maren.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "He already dropped half the matches in the surf.",
    "nextOrSilence": 4,
    "durationSec": 7.92,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      },
      {
        "lineIdx": 1,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 4,
    "act": "prologue",
    "speaker": "Theo",
    "line": "Iris texted from the bluff. She brought Nadia along after all.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "I thought you and Nadia hadn't spoken since Callum's service.",
    "choices": [
      {
        "label": "I DIDN'T INVITE HER.",
        "tone": "olive",
        "nextNode": 5,
        "relDelta": [
          0,
          0,
          -2,
          -1
        ]
      },
      {
        "label": "WHAT DID SHE SAY?",
        "tone": "slate",
        "nextNode": 6,
        "relDelta": [
          0,
          1,
          1,
          0
        ]
      },
      {
        "label": "WE ALL MISS CALLUM.",
        "tone": "brown",
        "nextNode": 7,
        "relDelta": [
          1,
          1,
          2,
          1
        ]
      }
    ],
    "nextOrSilence": 8,
    "durationSec": 10.06,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 5,
    "act": "prologue",
    "speaker": "Maren",
    "line": "She walked out when things got hard. An island trip won't fix that.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Let's just hike the tide caves before they get down here.",
    "nextOrSilence": 9,
    "durationSec": 8.59,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      },
      {
        "lineIdx": 1,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 6,
    "act": "prologue",
    "speaker": "Theo",
    "line": "Said she kept a pocket logbook of Callum's and wanted to return it.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Maybe give her five minutes after we check the north caves.",
    "nextOrSilence": 9,
    "durationSec": 7.89,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 7,
    "act": "prologue",
    "speaker": "Maren",
    "line": "Callum loved this old coastline. Nadia belongs here as much as we do.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "We'll catch up with them at the plaza right after the caves.",
    "nextOrSilence": 9,
    "durationSec": 8.81,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 8,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Maren? Silent treatment? Alright - let's walk it off up the shore.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "The Sea Caves are just past the driftwood marker.",
    "nextOrSilence": 9,
    "durationSec": 8.47,
    "finishFlag": "SILENCE_STREAK_1",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      },
      {
        "lineIdx": 1,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 9,
    "act": "prologue",
    "speaker": "Theo",
    "line": "Bring your pocket radio, Maren. Folks say dead stations still carry in the stone.",
    "nextOrSilence": -1,
    "durationSec": 6.65,
    "finishFlag": "PROLOGUE_DONE",
    "finishAct": "act1_caves",
    "finishWarp": {
      "location": "sea_caves",
      "spawnX": 488
    },
    "finishPhoto": 0,
    "doneObjective": "ARRIVE_COVE",
    "nextObjective": "TUNE_SEA_CAVES",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 10,
    "act": "act1_caves",
    "speaker": "Theo",
    "line": "Look at that teal vein in the slate. My compass needle won't stop spinning.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Try your radio near the deep wall - press up and dial 96.4 MHz.",
    "choices": [
      {
        "label": "IT'S JUST MINERALS.",
        "tone": "olive",
        "nextNode": 11,
        "relDelta": [
          -1,
          -1,
          0,
          0
        ]
      },
      {
        "label": "WHY 96.4 SPECIFICALLY?",
        "tone": "slate",
        "nextNode": 12,
        "relDelta": [
          0,
          1,
          0,
          0
        ]
      },
      {
        "label": "STAY CLOSE, BOTH OF YOU.",
        "tone": "brown",
        "nextNode": 13,
        "relDelta": [
          1,
          1,
          0,
          0
        ]
      }
    ],
    "nextOrSilence": -1,
    "durationSec": 11.78,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 11,
    "act": "act1_caves",
    "speaker": "Toby",
    "line": "Minerals don't freeze sea spray in mid-air. Open the radio, Maren.",
    "nextOrSilence": -1,
    "durationSec": 4.49,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 12,
    "act": "act1_caves",
    "speaker": "Theo",
    "line": "Clara Vance wrote it on the boat dock plaque. Hit up and lock 96.4 MHz.",
    "nextOrSilence": -1,
    "durationSec": 6.91,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 13,
    "act": "act1_caves",
    "speaker": "Maren",
    "line": "Something's humming behind the rock. Let me sweep 96.4 on the dial.",
    "nextOrSilence": -1,
    "durationSec": 5.71,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 14,
    "act": "act1_caves",
    "speaker": "Meridian",
    "line": "Is. Exit. Possible? Carrier locked on 96.4.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "The air just tore in half - Toby, cover your eyes!",
    "choices": [
      {
        "label": "SHUT IT OFF NOW!",
        "tone": "olive",
        "nextNode": 15,
        "relDelta": [
          0,
          0,
          0,
          0
        ]
      },
      {
        "label": "WHO'S ON 96.4?",
        "tone": "slate",
        "nextNode": 16,
        "relDelta": [
          0,
          1,
          0,
          0
        ]
      },
      {
        "label": "WAIT - CALLUM?",
        "tone": "brown",
        "nextNode": 17,
        "relDelta": [
          1,
          0,
          0,
          0
        ]
      }
    ],
    "nextOrSilence": 17,
    "durationSec": 11.9,
    "supernaturalText": "IS. EXIT. POSSIBLE?",
    "radioPipSpeaker": "Meridian",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Meridian",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 15,
    "act": "act1_caves",
    "speaker": "Toby",
    "line": "The dial's frozen! A triangle of white static is pulling us up!",
    "nextOrSilence": 18,
    "durationSec": 4.75,
    "supernaturalText": "LEAVE",
    "radioPipSpeaker": "Meridian",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 16,
    "act": "act1_caves",
    "speaker": "Meridian",
    "line": "Forty-one crew. SS Meridian. No land in sight since forty-seven.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Wait - the floor is gone!",
    "nextOrSilence": 18,
    "durationSec": 10.89,
    "supernaturalText": "FORTY-ONE",
    "radioPipSpeaker": "Meridian",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Meridian",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 17,
    "act": "act1_caves",
    "speaker": "Maren",
    "line": "It sounded like my brother's cadence under all that static!",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Maren, watch out - the cavern is splitting!",
    "nextOrSilence": 18,
    "durationSec": 7.39,
    "supernaturalText": "OPEN",
    "radioPipSpeaker": "Meridian",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      },
      {
        "lineIdx": 1,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 18,
    "act": "act1_caves",
    "speaker": "Meridian",
    "line": "Can. We. Cross. Back? See you at the museum.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Hold on, Maren - everything just reset!",
    "nextOrSilence": -1,
    "durationSec": 10.56,
    "supernaturalText": "CAN. WE. CROSS. BACK?",
    "radioPipSpeaker": "Meridian",
    "glitch": true,
    "finishFlag": "RIFT_OPENED",
    "finishAct": "act2_island",
    "finishWarp": {
      "location": "foghorn_plaza",
      "spawnX": 780
    },
    "finishPhoto": 2,
    "finishAchievement": "RIFT_OPENED",
    "doneObjective": "TUNE_SEA_CAVES",
    "nextObjective": "CROSS_VIADUCT",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Meridian",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 20,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "My watch jumped two hours forward, and Theo's gone from beside us.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "We're outside the Maritime Museum. No sign of Iris or Nadia either.",
    "nextOrSilence": 21,
    "durationSec": 9.48,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      },
      {
        "lineIdx": 1,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 21,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "The viaduct trail is right over there. Maybe the relay tower can pick them up.",
    "nextOrSilence": -1,
    "durationSec": 5.13,
    "finishPhoto": 1,
    "nextObjective": "CROSS_VIADUCT",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 22,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "Maren? If you hear the relay - the concrete below me is folding inward!",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Look at that crimson beacon - her call's bouncing off the tower!",
    "nextOrSilence": 23,
    "durationSec": 9.72,
    "supernaturalText": "I AM",
    "radioPipSpeaker": "Nadia",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 23,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "Water in the bunker hall is rising upward! Please don't leave me in here!",
    "secondarySpeaker": "Toby",
    "secondaryLine": "She sounds half-phased out on the bridge speaker.",
    "choices": [
      {
        "label": "SHE'S PLAYING US.",
        "tone": "olive",
        "nextNode": 24,
        "relDelta": [
          -1,
          0,
          -2,
          0
        ]
      },
      {
        "label": "WHERE'S THAT SIGNAL?",
        "tone": "slate",
        "nextNode": 25,
        "relDelta": [
          1,
          0,
          1,
          0
        ]
      },
      {
        "label": "HANG ON, NADIA!",
        "tone": "brown",
        "nextNode": 26,
        "relDelta": [
          1,
          0,
          2,
          1
        ]
      }
    ],
    "nextOrSilence": 27,
    "durationSec": 9.48,
    "radioPipSpeaker": "Nadia",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 24,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Nobody fakes a radio echo like that, Maren. Listen to the room static.",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "Please - the bunker door won't budge from inside!",
    "nextOrSilence": 28,
    "durationSec": 8.54,
    "radioPipSpeaker": "Nadia",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      },
      {
        "lineIdx": 1,
        "speaker": "Nadia",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 25,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Two paths split past this arch: the bunker right below, and Pine Ridge up north.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Nadia's inside the bunker. Theo was headed toward Signal Tower.",
    "nextOrSilence": 28,
    "durationSec": 9.84,
    "radioPipSpeaker": "Nadia",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      },
      {
        "lineIdx": 1,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 26,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "Thank God - your voice actually came through! The bunker door is on the viaduct!",
    "secondarySpeaker": "Toby",
    "secondaryLine": "We can reach both her and Theo from here, either order.",
    "nextOrSilence": 28,
    "durationSec": 10.2,
    "radioPipSpeaker": "Nadia",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 27,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "Maren? Are you there? The line just went dead silent...",
    "secondarySpeaker": "Toby",
    "secondaryLine": "She's locked in the bunker, and Theo's up by the tower. Your call which first.",
    "nextOrSilence": 28,
    "durationSec": 10.61,
    "radioPipSpeaker": "Nadia",
    "finishFlag": "SILENCE_STREAK_2",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 28,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Door to Breakwater Bunker's on the right; Pine Ridge trail leads to the tower.",
    "nextOrSilence": 29,
    "durationSec": 4.85,
    "finishFlag": "MET_NADIA_CALL",
    "finishPhoto": 3,
    "doneObjective": "CROSS_VIADUCT",
    "nextObjective": "FIND_THEO",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 29,
    "act": "act2_island",
    "speaker": "Maren",
    "line": "We're not leaving anyone on this rock alone. Let's move.",
    "nextOrSilence": -1,
    "durationSec": 4.53,
    "nextObjective": "FIND_NADIA",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 30,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "You cleared six feet over black surf without even blinking!",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Look - the Signal Tower beacon is just past those pines.",
    "choices": [
      {
        "label": "NO TIME TO HESITATE.",
        "tone": "olive",
        "nextNode": 31,
        "relDelta": [
          0,
          0,
          0,
          0
        ]
      },
      {
        "label": "CHECK THE RIDGE LOG.",
        "tone": "slate",
        "nextNode": 31,
        "relDelta": [
          1,
          0,
          0,
          0
        ]
      },
      {
        "label": "YOU MADE IT TOO.",
        "tone": "brown",
        "nextNode": 31,
        "relDelta": [
          2,
          0,
          0,
          0
        ]
      }
    ],
    "nextOrSilence": 31,
    "durationSec": 8.98,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      },
      {
        "lineIdx": 1,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 31,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Every pine cone up here is buzzing like a power line. Stay sharp.",
    "nextOrSilence": -1,
    "durationSec": 4.75,
    "finishFlag": "CHASM_JUMPED",
    "finishPhoto": 4,
    "finishAchievement": "LEAP_OF_FAITH",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 32,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Don't step on the grate - don't step on the grate - don't step on the grate -",
    "secondarySpeaker": "Toby",
    "secondaryLine": "His eyes are stuck on a tape loop! Dial 92.7 MHz on your radio!",
    "choices": [
      {
        "label": "THEO, SNAP OUT OF IT!",
        "tone": "olive",
        "nextNode": 33,
        "relDelta": [
          0,
          -1,
          0,
          0
        ]
      },
      {
        "label": "TRYING 92.7 MHZ NOW.",
        "tone": "slate",
        "nextNode": 33,
        "relDelta": [
          0,
          1,
          0,
          0
        ]
      },
      {
        "label": "FOLLOW MY VOICE, THEO.",
        "tone": "brown",
        "nextNode": 33,
        "relDelta": [
          0,
          2,
          0,
          0
        ]
      }
    ],
    "nextOrSilence": 33,
    "durationSec": 10.68,
    "supernaturalText": "AGAIN",
    "radioPipSpeaker": "Theo",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 33,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Press up to open the pocket radio and lock 92.7 MHz to break his signal!",
    "nextOrSilence": -1,
    "durationSec": 6.07,
    "radioPipSpeaker": "Theo",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 35,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Iris found Clara's vault key before they got separated. Check Keepers Vault next!",
    "nextOrSilence": -1,
    "durationSec": 6.57,
    "finishFlag": "THEO_RESCUED",
    "finishPhoto": 4,
    "finishAchievement": "THEO_RESCUED",
    "doneObjective": "FIND_THEO",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 36,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Whoa - it felt like twenty minutes of falling through white noise!",
    "secondarySpeaker": "Maren",
    "secondaryLine": "You're back, Theo. Breathe for a second.",
    "choices": [
      {
        "label": "WE HAVE TO KEEP MOVING.",
        "tone": "olive",
        "nextNode": 37,
        "relDelta": [
          0,
          -1,
          0,
          0
        ]
      },
      {
        "label": "WHAT DID YOU SEE?",
        "tone": "slate",
        "nextNode": 38,
        "relDelta": [
          0,
          1,
          0,
          0
        ]
      },
      {
        "label": "I'VE GOT YOU, THEO.",
        "tone": "brown",
        "nextNode": 39,
        "relDelta": [
          1,
          2,
          0,
          1
        ]
      }
    ],
    "nextOrSilence": 38,
    "durationSec": 8.3,
    "supernaturalText": "FREE",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      },
      {
        "lineIdx": 1,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 37,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Right. No sitting still when the sky's rewinding itself.",
    "nextOrSilence": 35,
    "durationSec": 5.42,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 38,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "A steel hull under green water. Crew calling out frequency 102.3 over and over.",
    "nextOrSilence": 35,
    "durationSec": 7.41,
    "finishFlag": "CLARA_CLUE_FOUND",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 39,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Thanks, Maren. Whatever is on this island, it doesn't let go without a fight.",
    "nextOrSilence": 35,
    "durationSec": 6.41,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 40,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "Stop at the doorway! Something inside these racks is speaking through my throat!",
    "secondarySpeaker": "Iris",
    "secondaryLine": "Maren, dial 98.9 MHz on your radio to sever the bunker feed!",
    "choices": [
      {
        "label": "ALWAYS ABOUT YOU, NADIA.",
        "tone": "olive",
        "nextNode": 41,
        "relDelta": [
          0,
          0,
          -2,
          -1
        ]
      },
      {
        "label": "LOCKING 98.9 MHZ NOW.",
        "tone": "slate",
        "nextNode": 42,
        "relDelta": [
          0,
          0,
          1,
          1
        ]
      },
      {
        "label": "CALLUM BROUGHT US HERE.",
        "tone": "brown",
        "nextNode": 43,
        "relDelta": [
          1,
          0,
          2,
          1
        ]
      }
    ],
    "nextOrSilence": 42,
    "durationSec": 12.19,
    "supernaturalText": "LISTEN",
    "radioPipSpeaker": "Nadia",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Iris"
      }
    ]
  },
  {
    "id": 41,
    "act": "act2_island",
    "speaker": "Iris",
    "line": "Not the time, Maren! Hit up and tune to 98.9 MHz before she collapses!",
    "nextOrSilence": -1,
    "durationSec": 6.43,
    "radioPipSpeaker": "Nadia",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Iris"
      }
    ]
  },
  {
    "id": 42,
    "act": "act2_island",
    "speaker": "Iris",
    "line": "I found the receiver coil - press up and hold 98.9 MHz to clear her!",
    "nextOrSilence": -1,
    "durationSec": 5.88,
    "radioPipSpeaker": "Nadia",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Iris"
      }
    ]
  },
  {
    "id": 43,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "I tried to keep his logbook safe, Maren... Now tune 98.9 and pull this thing off me!",
    "nextOrSilence": -1,
    "durationSec": 7.34,
    "radioPipSpeaker": "Nadia",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 44,
    "act": "act2_island",
    "speaker": "Meridian",
    "line": "October 1947. Our SOS hit this battery. Coastal shells cracked our hull.",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "They think we're part of the cover-up - all forty-one are still on the band!",
    "choices": [
      {
        "label": "EIGHTY YEARS AGO!",
        "tone": "olive",
        "nextNode": 46,
        "relDelta": [
          -1,
          0,
          -1,
          0
        ]
      },
      {
        "label": "HOW DO WE CLOSE THIS?",
        "tone": "slate",
        "nextNode": 47,
        "relDelta": [
          1,
          0,
          1,
          1
        ]
      },
      {
        "label": "YOU WERE ONLY SCARED.",
        "tone": "brown",
        "nextNode": 48,
        "relDelta": [
          1,
          0,
          2,
          2
        ]
      }
    ],
    "nextOrSilence": 47,
    "durationSec": 15.12,
    "supernaturalText": "OCTOBER 1947",
    "radioPipSpeaker": "Meridian",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Meridian",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Nadia",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 46,
    "act": "act2_island",
    "speaker": "Meridian",
    "line": "Time has no shore down here, daughter of the point.",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "The walls are melting back to Ferry Cove - hang on!",
    "nextOrSilence": 49,
    "durationSec": 8.93,
    "supernaturalText": "NO SHORE",
    "radioPipSpeaker": "Meridian",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Meridian",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Nadia",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 47,
    "act": "act2_island",
    "speaker": "Iris",
    "line": "Clara Vance built a counter-transmitter in Keepers Vault below the museum!",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "The static is rewinding us - Maren, don't let go!",
    "nextOrSilence": 49,
    "durationSec": 9.26,
    "supernaturalText": "VAULT",
    "finishFlag": "CLARA_CLUE_FOUND",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Iris"
      },
      {
        "lineIdx": 1,
        "speaker": "Nadia",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 48,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "I ran after Callum's accident because every wave sounded like his name.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "We're not running tonight. Hold on - the room is slipping!",
    "nextOrSilence": 49,
    "durationSec": 9.19,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia"
      },
      {
        "lineIdx": 1,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 49,
    "act": "act2_island",
    "speaker": "Maren",
    "line": "Sunlight? No... This is last autumn at the dock.",
    "nextOrSilence": 50,
    "durationSec": 4.61,
    "supernaturalText": "REMEMBER",
    "glitch": true,
    "finishFlag": "NADIA_RESOLVED",
    "finishAct": "flashback",
    "finishWarp": {
      "location": "ferry_cove",
      "spawnX": 1268
    },
    "finishAchievement": "NADIA_RESOLVED",
    "doneObjective": "FIND_NADIA",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 50,
    "act": "flashback",
    "speaker": "Callum",
    "line": "Hey, little sis. Got the mainland coastal fellowship letter this morning.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Callum... you're supposed to take the late crossing next Friday.",
    "nextOrSilence": 51,
    "durationSec": 9.31,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Callum"
      },
      {
        "lineIdx": 1,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 51,
    "act": "flashback",
    "speaker": "Callum",
    "line": "If I go inland, I miss the winter ferry runs. Should I take it or stay here?",
    "choices": [
      {
        "label": "STAY HOME WITH US.",
        "tone": "olive",
        "nextNode": 52,
        "relDelta": [
          0,
          0,
          0,
          0
        ]
      },
      {
        "label": "WHY ASK ME TONIGHT?",
        "tone": "slate",
        "nextNode": 53,
        "relDelta": [
          0,
          0,
          0,
          0
        ],
        "setFlag": "MAREN_CALM_TONE"
      },
      {
        "label": "TAKE THE FELLOWSHIP.",
        "tone": "brown",
        "nextNode": 54,
        "relDelta": [
          1,
          1,
          1,
          1
        ],
        "setFlag": "CALLUM_SAVED"
      }
    ],
    "nextOrSilence": 55,
    "durationSec": 6.26,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Callum"
      }
    ]
  },
  {
    "id": 52,
    "act": "flashback",
    "speaker": "Callum",
    "line": "Alright. Home it is. We'll watch the lighthouse together every winter.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "No - wait - the ferry bell is ringing backward!",
    "nextOrSilence": 56,
    "durationSec": 8.35,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Callum"
      },
      {
        "lineIdx": 1,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 53,
    "act": "flashback",
    "speaker": "Callum",
    "line": "Because you always tell the truth, even when it stings. See you around, Maren.",
    "nextOrSilence": 56,
    "durationSec": 5.47,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Callum"
      }
    ]
  },
  {
    "id": 54,
    "act": "flashback",
    "speaker": "Callum",
    "line": "Good call. I'll drive inland Monday before the squall hits. Take care of Nadia.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Just don't get on that boat, Callum. Promise me.",
    "nextOrSilence": 56,
    "durationSec": 9.21,
    "supernaturalText": "REWRITTEN",
    "finishFlag": "CALLUM_SAVED",
    "finishAchievement": "CALLUM_REMEMBERED",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Callum"
      },
      {
        "lineIdx": 1,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 55,
    "act": "flashback",
    "speaker": "Callum",
    "line": "Quiet as ever. Guess the tide already decided for me.",
    "nextOrSilence": 56,
    "durationSec": 4.22,
    "finishFlag": "SILENCE_STREAK_3",
    "finishAchievement": "QUIET_LISTENER",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Callum"
      }
    ]
  },
  {
    "id": 56,
    "act": "flashback",
    "speaker": "Theo",
    "line": "Maren, wake up! The vault hatch below the museum just unlocked!",
    "nextOrSilence": -1,
    "durationSec": 5.88,
    "finishFlag": "FLASHBACK_DONE",
    "finishAct": "act3_vault",
    "finishWarp": {
      "location": "keepers_vault",
      "spawnX": 536
    },
    "finishPhoto": 5,
    "nextObjective": "DESCEND_VAULT",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 60,
    "act": "act3_vault",
    "speaker": "Clara",
    "line": "Log 13 was right: 102.3 MHz is the counter-carrier wave.",
    "secondarySpeaker": "Meridian",
    "secondaryLine": "Leave one host in the vault, and the four of you walk out now.",
    "nextOrSilence": 61,
    "durationSec": 12.02,
    "supernaturalText": "CHOOSE",
    "radioPipSpeaker": "Meridian",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Clara",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Meridian",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 61,
    "act": "act3_vault",
    "speaker": "Nadia",
    "line": "It's holding my shadow to the console - whatever you do, do it now!",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Maren! The vacuum rig can still broadcast on 102.3 MHz!",
    "nextOrSilence": 62,
    "durationSec": 10.89,
    "radioPipSpeaker": "Meridian",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 62,
    "act": "act3_vault",
    "speaker": "Meridian",
    "line": "Named in the static: one voice stays, or none of you leave.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Choose the bargain, sacrifice, or tune 102.3 MHz!",
    "choices": [
      {
        "label": "TAKE NADIA. LET US GO.",
        "tone": "olive",
        "nextNode": 63,
        "relDelta": [
          -2,
          -1,
          -5,
          -2
        ],
        "setFlag": "ENDING_BARGAIN_NADIA_LOST"
      },
      {
        "label": "TUNE COUNTER 102.3",
        "tone": "slate",
        "nextNode": 67,
        "relDelta": [
          1,
          1,
          1,
          1
        ],
        "setFlag": "CLARA_CLUE_FOUND"
      },
      {
        "label": "TAKE ME INSTEAD.",
        "tone": "brown",
        "nextNode": 65,
        "relDelta": [
          2,
          2,
          3,
          2
        ],
        "setFlag": "ENDING_SACRIFICE_MAREN"
      }
    ],
    "nextOrSilence": 63,
    "durationSec": 11.4,
    "supernaturalText": "ONE STAYS",
    "radioPipSpeaker": "Meridian",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Meridian",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 63,
    "act": "act3_vault",
    "speaker": "Nadia",
    "line": "Maren? Wait - why can't anyone see my hands?!",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Who are you talking to, Maren? There's only four of us here...",
    "nextOrSilence": 64,
    "durationSec": 9.29,
    "supernaturalText": "ERASED",
    "radioPipSpeaker": "Meridian",
    "finishFlag": "ENDING_BARGAIN_NADIA_LOST",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 64,
    "act": "act3_vault",
    "speaker": "Maren",
    "line": "The vault doors swing open to empty fog. I alone remember her name.",
    "nextOrSilence": -1,
    "durationSec": 5.49,
    "finishFlag": "ENDING_BARGAIN_NADIA_LOST",
    "finishAct": "epilogue",
    "finishPhoto": 6,
    "doneObjective": "DESCEND_VAULT",
    "triggersEpilogue": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 65,
    "act": "act3_vault",
    "speaker": "Maren",
    "line": "Run up the stairs, all of you! I'm latching the bulkhead from inside!",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "No, Maren - don't lock us out! You saved Callum and me both!",
    "nextOrSilence": 66,
    "durationSec": 11.25,
    "supernaturalText": "SEALED",
    "radioPipSpeaker": "Maren",
    "finishFlag": "ENDING_SACRIFICE_MAREN",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      },
      {
        "lineIdx": 1,
        "speaker": "Nadia",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 66,
    "act": "act3_vault",
    "speaker": "Meridian",
    "line": "One keeper remains at the console. The rest cross the dawn.",
    "nextOrSilence": -1,
    "durationSec": 6.6,
    "finishFlag": "ENDING_SACRIFICE_MAREN",
    "finishAct": "epilogue",
    "finishPhoto": 6,
    "doneObjective": "DESCEND_VAULT",
    "triggersEpilogue": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Meridian",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 67,
    "act": "act3_vault",
    "speaker": "Toby",
    "line": "Open the radio now and hold 102.3 MHz against the vault transmitter!",
    "secondarySpeaker": "Clara",
    "secondaryLine": "Match the harmonic - do not let the needle drift!",
    "nextOrSilence": -1,
    "durationSec": 10.1,
    "supernaturalText": "102.3 MHz",
    "radioPipSpeaker": "Clara",
    "finishFlag": "CLARA_CLUE_FOUND",
    "doneObjective": "DESCEND_VAULT",
    "nextObjective": "RELEASE_MERIDIAN",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      },
      {
        "lineIdx": 1,
        "speaker": "Clara",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 68,
    "act": "act3_vault",
    "speaker": "Meridian",
    "line": "Carrier harmonic locked. The water above is clear. We remember home.",
    "secondarySpeaker": "Clara",
    "secondaryLine": "Forty-one crew signals dissolving into first light.",
    "nextOrSilence": 69,
    "durationSec": 12.33,
    "supernaturalText": "RESONANCE",
    "radioPipSpeaker": "Meridian",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Meridian",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Clara",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 69,
    "act": "act3_vault",
    "speaker": "Nadia",
    "line": "The static's gone! Toby, Theo, Iris - everyone made it out!",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Look through the hatch - sunrise over Breakwater Point!",
    "nextOrSilence": 70,
    "durationSec": 9.86,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia"
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 70,
    "act": "act3_vault",
    "speaker": "Maren",
    "line": "No more ghosts on the band. Just us, the morning ferry, and what comes next.",
    "nextOrSilence": -1,
    "durationSec": 6.14,
    "finishFlag": "ENDING_RELEASE_ALL_SAVED",
    "finishAct": "epilogue",
    "finishPhoto": 6,
    "finishAchievement": "MERIDIAN_FREED",
    "doneObjective": "RELEASE_MERIDIAN",
    "triggersEpilogue": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 72,
    "act": "prologue",
    "speaker": "Maren",
    "line": "[104.7 Loop Signal] Maren, listen: don't dial 96.4 in the caves. Take the ferry home.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Wait - why did that tape have your exact voice on it?!",
    "choices": [
      {
        "label": "IGNORE THE TAPE.",
        "tone": "olive",
        "nextNode": 74,
        "relDelta": [
          -1,
          0,
          0,
          0
        ]
      },
      {
        "label": "IT'S ME FROM LOOP 1.",
        "tone": "slate",
        "nextNode": 74,
        "relDelta": [
          1,
          1,
          0,
          0
        ],
        "setFlag": "LOOP_WARNED_SELF"
      },
      {
        "label": "WE CAN BREAK THIS.",
        "tone": "brown",
        "nextNode": 74,
        "relDelta": [
          2,
          1,
          1,
          1
        ],
        "setFlag": "LOOP_WARNED_SELF"
      }
    ],
    "nextOrSilence": 74,
    "durationSec": 12.5,
    "supernaturalText": "DO NOT LAND",
    "radioPipSpeaker": "Maren",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      },
      {
        "lineIdx": 1,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 74,
    "act": "prologue",
    "speaker": "Theo",
    "line": "Whatever sent that message from tomorrow - we heard it in time.",
    "nextOrSilence": -1,
    "durationSec": 4.44,
    "supernaturalText": "CYCLE BROKEN",
    "finishFlag": "LOOP_WARNED_SELF",
    "finishAchievement": "BREAK_THE_LOOP",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      }
    ]
  }
];

export function findNode(id: number): StoryNode | undefined {
  return STORY_NODES.find((node) => node.id === id);
}

export const FIELD_LOGS: FieldLogEntry[] = [
  {
    "id": 0,
    "title": "Log 01 - October squall",
    "year": "1947",
    "location": "ferry_cove",
    "excerpt": "Battery fired three salvos at a vessel squawking code we could not parse."
  },
  {
    "id": 1,
    "title": "Log 02 - SS Meridian",
    "year": "1947",
    "location": "ferry_cove",
    "excerpt": "Forty-one souls on the manifest. No debris washed up, only warm salt fog."
  },
  {
    "id": 2,
    "title": "Log 03 - slate resonance",
    "year": "1949",
    "location": "sea_caves",
    "excerpt": "Cavern quartz holds standing waves near 96.4 MHz whenever tide drops."
  },
  {
    "id": 3,
    "title": "Log 04 - frost in July",
    "year": "1951",
    "location": "sea_caves",
    "excerpt": "Opened my pocket receiver at low water. Breath turned to ice on the dial."
  },
  {
    "id": 4,
    "title": "Log 05 - museum lease",
    "year": "1955",
    "location": "foghorn_plaza",
    "excerpt": "Bought the old harbor office to shield the basement shafts from kids."
  },
  {
    "id": 5,
    "title": "Log 06 - plaza lantern",
    "year": "1958",
    "location": "foghorn_plaza",
    "excerpt": "Three portraits in the lobby change faces whenever the foghorn sounds."
  },
  {
    "id": 6,
    "title": "Log 07 - span relay",
    "year": "1962",
    "location": "relay_viaduct",
    "excerpt": "The stone bridge amplifies human voices across wrong hours of the night."
  },
  {
    "id": 7,
    "title": "Log 08 - Pine Ridge gap",
    "year": "1965",
    "location": "pine_ridge",
    "excerpt": "Rocks split clean after the tremor. Only fools or runners leap the chasm."
  },
  {
    "id": 8,
    "title": "Log 09 - tower echo",
    "year": "1969",
    "location": "signal_tower",
    "excerpt": "Watchman repeated one phrase for four hours until we pulled 92.7 MHz."
  },
  {
    "id": 9,
    "title": "Log 10 - bunker coils",
    "year": "1972",
    "location": "breakwater_bunker",
    "excerpt": "The crew seeks a familiar voice at 98.9 MHz to anchor back into flesh."
  },
  {
    "id": 10,
    "title": "Log 11 - time in the wire",
    "year": "1974",
    "location": "breakwater_bunker",
    "excerpt": "If they offer a bargain for one life, remember the band can be released."
  },
  {
    "id": 11,
    "title": "Log 12 - counter rig",
    "year": "1976",
    "location": "keepers_vault",
    "excerpt": "Wired dual vacuum tubes below floor three to invert their carrier phase."
  },
  {
    "id": 12,
    "title": "Log 13 - 102.3 MHz",
    "year": "1978",
    "location": "keepers_vault",
    "excerpt": "My hands are too old to turn the dial. Tune 102.3 MHz and set them free."
  }
];

export const PHOTOS: PhotoEntry[] = [
  {
    "id": 0,
    "title": "Ferry Cove Bonfire",
    "location": "ferry_cove",
    "caption": "Last driftwood fire before the caves.",
    "image": "assets/photos/photo_01.webp"
  },
  {
    "id": 1,
    "title": "Pier Snapshot",
    "location": "foghorn_plaza",
    "caption": "Foghorn Plaza overlook above the surf.",
    "image": "assets/photos/photo_02.webp"
  },
  {
    "id": 2,
    "title": "Sea Caves Rift",
    "location": "sea_caves",
    "caption": "96.4 MHz tears the cavern air in two.",
    "image": "assets/photos/photo_03.webp"
  },
  {
    "id": 3,
    "title": "Relay Viaduct Span",
    "location": "relay_viaduct",
    "caption": "Crimson signal echoing off stone arches.",
    "image": "assets/photos/photo_04.webp"
  },
  {
    "id": 4,
    "title": "Signal Tower Beacon",
    "location": "signal_tower",
    "caption": "Pine Ridge chasm & the 92.7 MHz tower.",
    "image": "assets/photos/photo_05.webp"
  },
  {
    "id": 5,
    "title": "Callum at the Dock",
    "location": "ferry_cove",
    "caption": "Autumn dusk before the late ferry crossing.",
    "image": "assets/photos/photo_06.webp"
  },
  {
    "id": 6,
    "title": "Dawn Over Breakwater",
    "location": "keepers_vault",
    "caption": "First light after Keepers Vault clears.",
    "image": "assets/photos/photo_07.webp"
  }
];

export const ANOMALIES: AnomalyEntry[] = [
  {
    "id": 0,
    "freqTenths": 893,
    "location": "ferry_cove",
    "title": "Harbor buoy code",
    "subtitle": "Morse pulse repeats Callum's ferry number every seven seconds.",
    "speaker": "Meridian",
    "unlockNode": -1
  },
  {
    "id": 1,
    "freqTenths": 964,
    "location": "sea_caves",
    "title": "Meridian carrier",
    "subtitle": "Is. Exit. Possible? Water cold at seventy fathoms.",
    "speaker": "Meridian",
    "unlockNode": 14
  },
  {
    "id": 2,
    "freqTenths": 905,
    "location": "sea_caves",
    "title": "Brass bells",
    "subtitle": "Ship's watch bell rings under dry stone at low tide.",
    "speaker": "Meridian",
    "unlockNode": -1
  },
  {
    "id": 3,
    "freqTenths": 941,
    "location": "foghorn_plaza",
    "title": "Curator tape",
    "subtitle": "Clara Vance speaks: key to the lower vault hangs behind the map.",
    "speaker": "Clara",
    "unlockNode": -1
  },
  {
    "id": 4,
    "freqTenths": 1002,
    "location": "foghorn_plaza",
    "title": "Plaza weather",
    "subtitle": "1947 Forecast reads clear visibility before three shells land.",
    "speaker": "Meridian",
    "unlockNode": -1
  },
  {
    "id": 5,
    "freqTenths": 956,
    "location": "relay_viaduct",
    "title": "Bridge hum",
    "subtitle": "Reverberating footsteps count eleven arches from shore.",
    "speaker": "Nadia",
    "unlockNode": -1
  },
  {
    "id": 6,
    "freqTenths": 918,
    "location": "pine_ridge",
    "title": "Ridge static",
    "subtitle": "Pine wind carries old crew laughter above the chasm.",
    "speaker": "Meridian",
    "unlockNode": -1
  },
  {
    "id": 7,
    "freqTenths": 927,
    "location": "signal_tower",
    "title": "Theo loop",
    "subtitle": "Broken phrase clears as counter-signal pulls Theo free.",
    "speaker": "Theo",
    "unlockNode": 36
  },
  {
    "id": 8,
    "freqTenths": 989,
    "location": "breakwater_bunker",
    "title": "Bunker bridge",
    "subtitle": "Engine room telegraph clangs full astern in the walls.",
    "speaker": "Meridian",
    "unlockNode": 44
  },
  {
    "id": 9,
    "freqTenths": 1061,
    "location": "breakwater_bunker",
    "title": "Meridian logbook",
    "subtitle": "Roll call reads forty-one names ending at sunrise.",
    "speaker": "Meridian",
    "unlockNode": -1
  },
  {
    "id": 10,
    "freqTenths": 1023,
    "location": "keepers_vault",
    "title": "Counter carrier",
    "subtitle": "Phase inversion harmonic opens clear passage to dawn.",
    "speaker": "Clara",
    "unlockNode": 68
  },
  {
    "id": 11,
    "freqTenths": 1047,
    "location": "ferry_cove",
    "title": "Tomorrow echo",
    "subtitle": "Future Maren: leave the caves alone and turn the ferry around.",
    "speaker": "Maren",
    "unlockNode": 72,
    "ngPlusOnly": true
  }
];

export const ACHIEVEMENTS: AchievementEntry[] = [
  {
    "id": "LEAP_OF_FAITH",
    "title": "Leap of Faith",
    "description": "Clear the Pine Ridge chasm without hesitation.",
    "photoIndex": 4
  },
  {
    "id": "RIFT_OPENED",
    "title": "First Tear",
    "description": "Tune 96.4 MHz inside the Sea Caves.",
    "photoIndex": 2
  },
  {
    "id": "THEO_RESCUED",
    "title": "Signal Broken",
    "description": "Pull Theo free from the 92.7 MHz tower loop.",
    "photoIndex": 4
  },
  {
    "id": "NADIA_RESOLVED",
    "title": "Through the Door",
    "description": "Confront the Meridian signal with Nadia at 98.9 MHz.",
    "photoIndex": 3
  },
  {
    "id": "CALLUM_REMEMBERED",
    "title": "Rewrite the Tide",
    "description": "Convince Callum to take the inland fellowship.",
    "photoIndex": 5
  },
  {
    "id": "MERIDIAN_FREED",
    "title": "Clear Frequency",
    "description": "Tune 102.3 MHz to release all 41 crew of SS Meridian.",
    "photoIndex": 6
  },
  {
    "id": "VANCE_ARCHIVE_1",
    "title": "Vance Archive I",
    "description": "Recover at least 4 of Clara Vance's field logs."
  },
  {
    "id": "VANCE_ARCHIVE_2",
    "title": "Vance Archive II",
    "description": "Recover at least 9 of Clara Vance's field logs."
  },
  {
    "id": "VANCE_ARCHIVE_3",
    "title": "Vance Archive III",
    "description": "Complete all 13 field logs from 1947-1978."
  },
  {
    "id": "ALL_SNAPSHOTS",
    "title": "Pocket Polaroids",
    "description": "Capture all 7 Instant Snapshots across the island.",
    "photoIndex": 1
  },
  {
    "id": "STATIC_HUNTER",
    "title": "Static Hunter",
    "description": "Log 10 or more shortwave anomalies on the dial."
  },
  {
    "id": "QUIET_LISTENER",
    "title": "Quiet Listener",
    "description": "Let the tide speak by choosing silence at a crossroads."
  },
  {
    "id": "BREAK_THE_LOOP",
    "title": "Break the Loop",
    "description": "Intercept your own 104.7 MHz warning in a new timeline.",
    "photoIndex": 0
  }
];

export function endingSummary(
  flags: Record<string, boolean>,
  affinity: [number, number, number, number],
  loopCount: number,
): { title: string; fates: string; bonds: string } {
  const has = (k: string): boolean => Boolean(flags[k]);
  const callumAlive = has('CALLUM_SAVED');
  const warned = has('LOOP_WARNED_SELF');

  let title: string;
  if (warned && loopCount > 0) {
    title = 'Loop Broken — Clear Harbor';
  } else if (has('ENDING_RELEASE_ALL_SAVED')) {
    title = callumAlive ? 'Dawn Over Breakwater — All Saved' : 'Clear Band — Meridian at Rest';
  } else if (has('ENDING_SACRIFICE_MAREN')) {
    title = callumAlive ? "Keeper's Seal — Maren Remains" : 'Locked Bulkhead — One Stays Behind';
  } else {
    title = 'The Bargain — A Missing Face';
  }

  let fates: string;
  if (warned && loopCount > 0) {
    fates = '104.7 MHz carried home. The crew never stepped inside the Sea Caves.';
  } else if (has('ENDING_RELEASE_ALL_SAVED')) {
    fates = callumAlive
      ? '41 souls freed at 102.3 MHz. Everyone boards the dawn ferry, and Callum texts from port.'
      : '41 souls released on 102.3 MHz. Maren, Toby, Theo, Nadia, and Iris sail home.';
  } else if (has('ENDING_SACRIFICE_MAREN')) {
    fates = callumAlive
      ? 'Toby, Theo, Nadia, and Iris escape; Callum lives. Maren keeps watch from the vault.'
      : 'Maren sealed the hatch from within so her friends could cross before sunrise.';
  } else if (callumAlive) {
    fates = 'Callum lives inland, but only Maren remembers Nadia lost in Keepers Vault.';
  } else {
    fates = 'Four walk out into empty fog. Nadia remains trapped inside the 1947 band.';
  }

  const totalBond = affinity[0] + affinity[1] + affinity[2] + affinity[3];
  let bonds: string;
  if (totalBond >= 6) {
    bonds = 'Bonds: Unbroken — Toby, Theo, Nadia, and Iris stand shoulder to shoulder.';
  } else if (totalBond >= 1) {
    bonds = 'Bonds: Mended — Quiet truths spoken on the bridge hold the crew together.';
  } else if (affinity[2] < 0) {
    bonds = 'Bonds: Strained — Old wounds with Nadia linger even after the static clears.';
  } else {
    bonds = 'Bonds: Guarded — Silence kept everyone moving, yet much remains unsaid.';
  }

  return { title, fates, bonds };
}
