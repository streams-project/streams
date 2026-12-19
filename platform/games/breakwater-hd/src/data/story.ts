import type {
  AchievementEntry,
  AnomalyEntry,
  EpiloguePolaroidCard,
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
    ],
    "silenceNode": 100
  },
  {
    "id": 1,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Hey, your mom asked me to watch out for you out here.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Callum was the one who promised we'd come back.",
    "nextOrSilence": 101,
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
    "nextOrSilence": 103,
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
    "nextOrSilence": 104,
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
    ],
    "silenceNode": 8
  },
  {
    "id": 5,
    "act": "prologue",
    "speaker": "Maren",
    "line": "She walked out when things got hard. An island trip won't fix that.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Let's just hike the tide caves before they get down here.",
    "nextOrSilence": 105,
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
    "nextOrSilence": 106,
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
    "nextOrSilence": 107,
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
    "nextOrSilence": 108,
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
    "nextOrSilence": 113,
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
    ],
    "silenceNode": 113
  },
  {
    "id": 11,
    "act": "act1_caves",
    "speaker": "Toby",
    "line": "Minerals don't freeze sea spray in mid-air. Open the radio, Maren.",
    "nextOrSilence": 114,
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
    "nextOrSilence": 115,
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
    "nextOrSilence": 116,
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
    "nextOrSilence": 120,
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
    ],
    "silenceNode": 120
  },
  {
    "id": 15,
    "act": "act1_caves",
    "speaker": "Toby",
    "line": "The dial's frozen! A triangle of white static is pulling us up!",
    "nextOrSilence": 117,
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
    "nextOrSilence": 118,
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
    "nextOrSilence": 119,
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
    "nextOrSilence": 121,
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
    ],
    "silenceNode": 27
  },
  {
    "id": 24,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Nobody fakes a radio echo like that, Maren. Listen to the room static.",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "Please - the bunker door won't budge from inside!",
    "nextOrSilence": 125,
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
    "nextOrSilence": 126,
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
    "nextOrSilence": 127,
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
    "nextOrSilence": 128,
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
        "nextNode": 132,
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
        "nextNode": 133,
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
    "nextOrSilence": 134,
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
    ],
    "silenceNode": 134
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
        "nextNode": 135,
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
        "nextNode": 136,
        "relDelta": [
          0,
          2,
          0,
          0
        ]
      }
    ],
    "nextOrSilence": 137,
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
    ],
    "silenceNode": 137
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
    "nextOrSilence": 138,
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
    ],
    "silenceNode": 138
  },
  {
    "id": 37,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Right. No sitting still when the sky's rewinding itself.",
    "nextOrSilence": 139,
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
    "nextOrSilence": 140,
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
    "nextOrSilence": 141,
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
    "nextOrSilence": 149,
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
    ],
    "silenceNode": 149
  },
  {
    "id": 41,
    "act": "act2_island",
    "speaker": "Iris",
    "line": "Not the time, Maren! Hit up and tune to 98.9 MHz before she collapses!",
    "nextOrSilence": 146,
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
    "nextOrSilence": 147,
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
    "nextOrSilence": 148,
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
    "nextOrSilence": 153,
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
    ],
    "silenceNode": 153
  },
  {
    "id": 46,
    "act": "act2_island",
    "speaker": "Meridian",
    "line": "Time has no shore down here, daughter of the point.",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "The walls are melting back to Ferry Cove - hang on!",
    "nextOrSilence": 154,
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
    "nextOrSilence": 155,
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
    "nextOrSilence": 156,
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
    ],
    "silenceNode": 55
  },
  {
    "id": 52,
    "act": "flashback",
    "speaker": "Callum",
    "line": "Alright. Home it is. We'll watch the lighthouse together every winter.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "No - wait - the ferry bell is ringing backward!",
    "nextOrSilence": 160,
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
    "nextOrSilence": 161,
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
    "nextOrSilence": 163,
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
    "nextOrSilence": 164,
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
    "nextOrSilence": -1,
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
    ],
    "conditionalNext": [
      {
        "requiresFlag": "TOBY_TRUSTED",
        "nextNode": 168
      },
      {
        "requiresFlag": "TOBY_FRICTION",
        "nextNode": 169
      },
      {
        "nextNode": 61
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
    ],
    "silenceNode": 63
  },
  {
    "id": 63,
    "act": "act3_vault",
    "speaker": "Nadia",
    "line": "Maren? Wait - why can't anyone see my hands?!",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Who are you talking to, Maren? There's only four of us here...",
    "nextOrSilence": 170,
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
    "nextOrSilence": 171,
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
    "nextOrSilence": -1,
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
    ],
    "conditionalNext": [
      {
        "requiresFlag": "CALLUM_SAVED",
        "nextNode": 175
      },
      {
        "nextNode": 70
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
        "nextNode": 176,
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
        "nextNode": 177,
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
        "nextNode": 178,
        "relDelta": [
          2,
          1,
          1,
          1
        ],
        "setFlag": "LOOP_WARNED_SELF"
      }
    ],
    "nextOrSilence": 179,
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
    ],
    "silenceNode": 179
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
  },
  {
    "id": 100,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Okay, silence works too. You've been doing that stare since the ferry ramp.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Cut her some slack, man, the harbor diesel smells like burnt toast.",
    "nextOrSilence": 4,
    "durationSec": 9.4,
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
    "id": 101,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Look, I know I showed up right after things fell apart. I'm not trying to replace Callum.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Good. Nobody touches his old green parka in the hall closet either.",
    "choices": [
      {
        "label": "SORRY, THAT WAS HARSH.",
        "tone": "brown",
        "nextNode": 102,
        "relDelta": [
          2,
          0,
          0,
          0
        ],
        "setFlag": "TOBY_TRUSTED"
      },
      {
        "label": "JUST STAY OUT OF MY WAY.",
        "tone": "olive",
        "nextNode": 102,
        "relDelta": [
          -2,
          0,
          0,
          0
        ],
        "setFlag": "TOBY_FRICTION"
      },
      {
        "label": "WAIT - DID MOM TEXT YOU?",
        "tone": "slate",
        "nextNode": 102,
        "relDelta": [
          0,
          0,
          0,
          0
        ],
        "setFlag": "TOBY_FRICTION"
      }
    ],
    "nextOrSilence": 102,
    "silenceNode": 102,
    "durationSec": 12.16,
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
    "id": 102,
    "act": "prologue",
    "speaker": "Theo",
    "line": "Can we please not fight before the embers even catch? Look out at the buoy.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Wait, why is the channel marker blinking twice as fast as ten minutes ago?",
    "nextOrSilence": 4,
    "durationSec": 10.76,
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
    "id": 103,
    "act": "prologue",
    "speaker": "Maren",
    "line": "Callum swore you could bounce shortwave clear to the mainland on calm autumn nights.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Well, wait till we test this pocket receiver inside the tide caves.",
    "nextOrSilence": 4,
    "durationSec": 9.74,
    "finishFlag": "TOBY_CURIOUS",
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
    "id": 104,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Honestly, moving into your mom's house felt like walking onto someone else's stage. Thanks for tonight.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Don't get mushy, you still owe me twenty bucks for ferry fries.",
    "nextOrSilence": 4,
    "durationSec": 10.42,
    "finishFlag": "TOBY_TRUSTED",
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
    "id": 105,
    "act": "prologue",
    "speaker": "Theo",
    "line": "Maren, she texted three times from the parking lot. She sounded shaken.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "She packed up and disappeared the week after the service, Theo.",
    "nextOrSilence": 109,
    "durationSec": 8.72,
    "finishFlag": "NADIA_COLD",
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
    "id": 106,
    "act": "prologue",
    "speaker": "Theo",
    "line": "Said she found his old tide charts tucked inside a radio manual and wants to hand them over.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Five minutes by the museum won't hurt once we stretch our legs.",
    "nextOrSilence": 109,
    "durationSec": 11.1,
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
    "id": 107,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Then let's treat tonight like a truce. Campfire first, awkward catch-ups later.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Deal. Nobody tells Nadia I burned half a bag of marshmallows.",
    "nextOrSilence": 109,
    "durationSec": 8.72,
    "finishFlag": "NADIA_WARM",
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
    "id": 108,
    "act": "prologue",
    "speaker": "Theo",
    "line": "Right. Say nothing and glare at the driftwood. Classic Maren.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Come on, let's hike before high water reaches the boards.",
    "nextOrSilence": 109,
    "durationSec": 7.7,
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
    "id": 109,
    "act": "prologue",
    "speaker": "Theo",
    "line": "Before we duck into the caves - campfire check-in. One honest answer, no dodging.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Oh boy, Theo's breaking out midnight group therapy already.",
    "choices": [
      {
        "label": "SKIP THE GAMES.",
        "tone": "olive",
        "nextNode": 110,
        "relDelta": [
          0,
          -1,
          0,
          0
        ]
      },
      {
        "label": "HOW'S THINGS WITH IRIS?",
        "tone": "slate",
        "nextNode": 111,
        "relDelta": [
          0,
          2,
          0,
          1
        ]
      },
      {
        "label": "TELL CALLUM'S STORY.",
        "tone": "brown",
        "nextNode": 112,
        "relDelta": [
          1,
          1,
          1,
          0
        ],
        "setFlag": "PROLOGUE_SHARED_MEMORY"
      }
    ],
    "nextOrSilence": 112,
    "silenceNode": 110,
    "durationSec": 10.12,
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
    "id": 110,
    "act": "prologue",
    "speaker": "Theo",
    "line": "Fair enough, buzzkill. Watch the wet moss past the headland.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Lead the way, Captain Buzzkill.",
    "nextOrSilence": 9,
    "durationSec": 6.0,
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
    "id": 111,
    "act": "prologue",
    "speaker": "Theo",
    "line": "She glanced at my sweater on the ferry and asked if I washed it in seawater, so... thriving.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Absolute poetry, Romeo.",
    "nextOrSilence": 9,
    "durationSec": 8.04,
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
    "id": 112,
    "act": "prologue",
    "speaker": "Maren",
    "line": "Callum used to dare me to hold my breath through the whole sea cave arch. Never beat his record.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Maybe tonight we finally see what's on the far side of it.",
    "nextOrSilence": 9,
    "durationSec": 11.44,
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
    "id": 113,
    "act": "act1_caves",
    "speaker": "Theo",
    "line": "Maren? Why did you freeze by the tide shelf? Do you feel that hum in your teeth too?",
    "secondarySpeaker": "Toby",
    "secondaryLine": "My fillings are practically buzzing. Open the pocket radio and sweep 96.4.",
    "nextOrSilence": 116,
    "durationSec": 11.1,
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
    "id": 114,
    "act": "act1_caves",
    "speaker": "Toby",
    "line": "Look at my watch glass \u2014 salt spray froze into fern shapes in two seconds flat.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Okay... yeah. Press R and dial 96.4 MHz. Something's humming behind this rock.",
    "nextOrSilence": -1,
    "durationSec": 10.76,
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
    "id": 115,
    "act": "act1_caves",
    "speaker": "Theo",
    "line": "Clara Vance underlined 96.4 three times on the dock chart. Just sweep the needle there.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Alright. Pocket radio up \u2014 let's hear what's hiding inside the wall.",
    "nextOrSilence": -1,
    "durationSec": 10.08,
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
    "id": 116,
    "act": "act1_caves",
    "speaker": "Toby",
    "line": "Wait, step back from the crack. The puddle at our boots just rippled backward.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Lock 96.4 MHz, Maren! Right there in the teal glow!",
    "nextOrSilence": -1,
    "durationSec": 9.06,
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
    "id": 117,
    "act": "act1_caves",
    "speaker": "Maren",
    "line": "The dial won't click off! The needle's rattling right inside the casing!",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Cover your eyes! Blue lightning is peeling off the rock!",
    "nextOrSilence": 18,
    "durationSec": 8.38,
    "radioPipSpeaker": "Meridian",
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
    "id": 118,
    "act": "act1_caves",
    "speaker": "Theo",
    "line": "Wait \u2014 seventy fathoms?! Breakwater Trench isn't even forty on harbor charts!",
    "secondarySpeaker": "Meridian",
    "secondaryLine": "THE WATER REMEMBERS US EVEN WHEN YOU DO NOT.",
    "nextOrSilence": 18,
    "durationSec": 8.04,
    "supernaturalText": "SEVENTY FATHOMS",
    "radioPipSpeaker": "Meridian",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      },
      {
        "lineIdx": 1,
        "speaker": "Meridian",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 119,
    "act": "act1_caves",
    "speaker": "Meridian",
    "line": "Come down to the pier, little sis. Didn't you miss your brother?",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Stop using his cadence! You're NOT Callum!",
    "nextOrSilence": 18,
    "durationSec": 7.36,
    "supernaturalText": "NOT CALLUM",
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
    "id": 120,
    "act": "act1_caves",
    "speaker": "Meridian",
    "line": "She listens without words. That makes the door easier to unlatch.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Maren, grab my sleeve \u2014 the whole cave just dropped out from under us!",
    "nextOrSilence": 18,
    "durationSec": 9.4,
    "supernaturalText": "SHE LISTENS",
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
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 121,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Seriously, my watch jumped two full hours. And that foghorn wasn't running when we landed.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Keep your voice low. Look around the plaza stone.",
    "choices": [
      {
        "label": "WE SPLIT UP? BAD MOVE.",
        "tone": "olive",
        "nextNode": 122,
        "relDelta": [
          -1,
          0,
          0,
          0
        ]
      },
      {
        "label": "WHO MOVED THOSE FRAMES?",
        "tone": "slate",
        "nextNode": 123,
        "relDelta": [
          1,
          0,
          0,
          0
        ]
      },
      {
        "label": "WE STICK TOGETHER NOW.",
        "tone": "brown",
        "nextNode": 124,
        "relDelta": [
          2,
          0,
          0,
          0
        ]
      }
    ],
    "nextOrSilence": 124,
    "silenceNode": 122,
    "durationSec": 10.46,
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
    "id": 122,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Hey, I didn't ask a glowing triangle to drop us on a cliff terrace, Maren!",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Right. Sorry. Let's cross Relay Viaduct and find Theo and Nadia.",
    "nextOrSilence": -1,
    "durationSec": 9.74,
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
    "id": 123,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Three empty wooden frames leaning against the stone wall. Earlier tonight those had ferry paintings in them.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Let's push east over Relay Viaduct before the mist chokes the lanterns.",
    "nextOrSilence": -1,
    "durationSec": 10.76,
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
    "id": 124,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Deal. Radio in one hand, eyes on the trail. Viaduct bridge starts just right of the plaza.",
    "nextOrSilence": -1,
    "durationSec": 6.68,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 125,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Stop and listen to that wet echo behind her voice. Nobody sets up reverb like that in an empty bunker.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Fine \u2014 either way she's panicked. Let's figure out how to reach her.",
    "nextOrSilence": -1,
    "conditionalNext": [
      {
        "requiresFlag": "TOBY_FRICTION",
        "nextNode": 129
      },
      {
        "requiresFlag": "TOBY_TRUSTED",
        "nextNode": 130
      },
      {
        "nextNode": 28
      }
    ],
    "durationSec": 12.12,
    "finishFlag": "NADIA_DOUBTED",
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
    "id": 126,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "That steel relay tower on the headland bounces straight down into the bunker hall and north to Pine Ridge.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "So Nadia's trapped in the concrete room below, and Theo's somewhere past the chasm.",
    "nextOrSilence": 28,
    "durationSec": 12.12,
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
    "id": 127,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "Maren \u2014 please hurry, the floor keeps breathing like cold iron!",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Hold on, Nadia! Stay near the heavy steel hatch \u2014 we're coming!",
    "nextOrSilence": 28,
    "durationSec": 8.72,
    "finishFlag": "NADIA_DEFENDED",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 128,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Why didn't you say anything?! She's yelling right through the bridge speaker!",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "Maren... please... don't walk past the door!",
    "nextOrSilence": -1,
    "conditionalNext": [
      {
        "requiresFlag": "TOBY_FRICTION",
        "nextNode": 131
      },
      {
        "nextNode": 28
      }
    ],
    "durationSec": 7.36,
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
    "id": 129,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "You do this with everyone, Maren \u2014 push away before anyone gets close enough to hurt you.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "You weren't here last winter, Toby. Drop it and keep walking.",
    "nextOrSilence": 28,
    "durationSec": 10.42,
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
    "id": 130,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Hey, look at me. I know she hurt you after the service, just... don't write her off tonight.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "...Yeah. Okay. Nobody gets left inside that room.",
    "nextOrSilence": 28,
    "durationSec": 9.74,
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
    "id": 131,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "One minute you let me in by the fire, next minute you ice out a friend screaming on a radio.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "I'm still walking toward the door, aren't I? Let's move.",
    "nextOrSilence": 28,
    "durationSec": 11.1,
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
    "id": 132,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "You didn't even test the cliff lip! Half that shale crumbled right behind your boots!",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Yet here we both are on solid pine needles. Keep moving.",
    "nextOrSilence": 31,
    "durationSec": 9.74,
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
    "id": 133,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Somebody carved '1947' and three dial notches right into the weathered fence rail.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Clara Vance marked frequencies all over this island. Tower's straight ahead.",
    "nextOrSilence": 31,
    "durationSec": 9.06,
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
    "id": 134,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Okay, silent broad jump over sixty feet of churning surf. Totally normal Friday.",
    "nextOrSilence": 31,
    "durationSec": 5.32,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 135,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Shouting at a haunted speaker won't break a loop! Open the radio and lock 92.7 MHz!",
    "nextOrSilence": -1,
    "durationSec": 6.34,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 136,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "...don't step on\u2014 wait... Maren? Keep talking\u2014 92.7...",
    "secondarySpeaker": "Toby",
    "secondaryLine": "He heard your voice through the static! Tune 92.7 MHz now!",
    "nextOrSilence": -1,
    "durationSec": 7.36,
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
    "id": 137,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Maren, say something! His breathing is slowing down to match the tower clicks!",
    "nextOrSilence": -1,
    "durationSec": 5.32,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 138,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Wait \u2014 let me catch my breath. Where's Nadia? Did you guys open the bunker already?",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Easy, Theo. Your watch is still spinning.",
    "nextOrSilence": -1,
    "conditionalNext": [
      {
        "requiresFlag": "NADIA_RESOLVED",
        "nextNode": 142
      },
      {
        "nextNode": 35
      }
    ],
    "durationSec": 8.72,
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
    "id": 139,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Right... well, thanks for pulling me out before that five-second tape chewed up my whole night.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Least we can do. Watch the wet roots going back down.",
    "nextOrSilence": -1,
    "conditionalNext": [
      {
        "requiresFlag": "NADIA_RESOLVED",
        "nextNode": 142
      },
      {
        "nextNode": 35
      }
    ],
    "durationSec": 10.08,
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
    "id": 140,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Plus Clara Vance's ink notes were floating in black water \u2014 102.3 MHz breaks their carrier.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Keepers Vault. Below Foghorn Plaza.",
    "nextOrSilence": -1,
    "conditionalNext": [
      {
        "requiresFlag": "NADIA_RESOLVED",
        "nextNode": 142
      },
      {
        "nextNode": 35
      }
    ],
    "durationSec": 8.04,
    "finishFlag": "CLARA_CLUE_FOUND",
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
    "id": 141,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Having you back beside me makes this half-bearable, Maren.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Always, Theo. We're sticking together till the ferry docks.",
    "nextOrSilence": -1,
    "conditionalNext": [
      {
        "requiresFlag": "NADIA_RESOLVED",
        "nextNode": 142
      },
      {
        "nextNode": 35
      }
    ],
    "durationSec": 7.02,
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
    "id": 142,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Hold on... you broke into a bunker, rescued Nadia, and THEN hiked across a chasm for me?",
    "secondarySpeaker": "Maren",
    "secondaryLine": "She was screaming through the viaduct speakers right beneath us, Theo!",
    "choices": [
      {
        "label": "SHE WAS CLOSER TO US.",
        "tone": "olive",
        "nextNode": 143,
        "relDelta": [
          0,
          -1,
          0,
          0
        ]
      },
      {
        "label": "IRIS WAS WITH HER TOO.",
        "tone": "slate",
        "nextNode": 144,
        "relDelta": [
          0,
          1,
          0,
          1
        ]
      },
      {
        "label": "I CAME AS FAST AS I COULD.",
        "tone": "brown",
        "nextNode": 145,
        "relDelta": [
          0,
          2,
          0,
          0
        ]
      }
    ],
    "nextOrSilence": 143,
    "silenceNode": 143,
    "durationSec": 11.82,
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
    "id": 143,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Yeah, sure. Two hundred yards away while I looped forty times on a steel ridge. Cool.",
    "nextOrSilence": 35,
    "durationSec": 6.34,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 144,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "Wait \u2014 Iris is down there safe? Okay, fine, excuse accepted. Let's get back to her fast.",
    "nextOrSilence": 35,
    "durationSec": 6.68,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 145,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "I know, I know... my ears are still ringing from 92.7. Thanks for coming up here, Maren.",
    "nextOrSilence": 35,
    "durationSec": 6.68,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 146,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "Please stop judging me for five seconds and dial 98.9! My teeth taste like copper wire!",
    "nextOrSilence": -1,
    "durationSec": 6.34,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 147,
    "act": "act2_island",
    "speaker": "Iris",
    "line": "The needle catches right on 98.9 MHz \u2014 hold it steady till the rack speakers pop!",
    "nextOrSilence": -1,
    "durationSec": 6.34,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Iris"
      }
    ]
  },
  {
    "id": 148,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "Callum kept every postcard you ever sent him in his duffel, Maren... please, 98.9!",
    "nextOrSilence": -1,
    "durationSec": 5.66,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 149,
    "act": "act2_island",
    "speaker": "Iris",
    "line": "Maren! Don't freeze in the doorway \u2014 open the radio and lock 98.9 MHz!",
    "nextOrSilence": -1,
    "durationSec": 5.66,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Iris"
      }
    ]
  },
  {
    "id": 150,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "You hiked clear up Signal Tower before opening a bunker door two hundred yards from the bridge?",
    "secondarySpeaker": "Iris",
    "secondaryLine": "She saved Theo first and came straight back, Nadia \u2014 look around, the walls are shifting!",
    "nextOrSilence": 49,
    "durationSec": 12.12,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia"
      },
      {
        "lineIdx": 1,
        "speaker": "Iris"
      }
    ]
  },
  {
    "id": 151,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "Wait \u2014 on the viaduct I heard you tell Toby I was faking it. Look at these wet walls, Maren!",
    "secondarySpeaker": "Maren",
    "secondaryLine": "I was wrong, alright?! I'm standing right beside you now!",
    "nextOrSilence": 49,
    "durationSec": 11.1,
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
    "id": 152,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "When you told me to hang on over the bridge radio, your voice kept them from pulling me under.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Hold onto my arm. Nobody stays behind tonight.",
    "nextOrSilence": 49,
    "durationSec": 10.08,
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
    "id": 153,
    "act": "act2_island",
    "speaker": "Meridian",
    "line": "Silence from the sister too. Like coastal fog swallowing a harbor bell.",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "Maren, the floor's dissolving \u2014 grab my sleeve!",
    "nextOrSilence": 49,
    "durationSec": 7.7,
    "supernaturalText": "BELL SILENT",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Meridian",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Nadia"
      }
    ]
  },
  {
    "id": 154,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "Tell them we aren't their enemy! They're terrified radio boys from a sunken patrol hull!",
    "secondarySpeaker": "Meridian",
    "secondaryLine": "FORTY-ONE NAMES. DO NOT FORGET US.",
    "nextOrSilence": -1,
    "conditionalNext": [
      {
        "requiresFlag": "THEO_RESCUED",
        "nextNode": 150
      },
      {
        "requiresFlag": "NADIA_DOUBTED",
        "nextNode": 151
      },
      {
        "requiresFlag": "NADIA_DEFENDED",
        "nextNode": 152
      },
      {
        "nextNode": 49
      }
    ],
    "durationSec": 8.04,
    "supernaturalText": "41 NAMES",
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia"
      },
      {
        "lineIdx": 1,
        "speaker": "Meridian",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 155,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "Clara Vance built a counter-harmonic below Foghorn Plaza \u2014 102.3 MHz breaks the anchor!",
    "secondarySpeaker": "Iris",
    "secondaryLine": "Hold onto my coat \u2014 the room is folding backward!",
    "nextOrSilence": -1,
    "conditionalNext": [
      {
        "requiresFlag": "THEO_RESCUED",
        "nextNode": 150
      },
      {
        "requiresFlag": "NADIA_DOUBTED",
        "nextNode": 151
      },
      {
        "requiresFlag": "NADIA_DEFENDED",
        "nextNode": 152
      },
      {
        "nextNode": 49
      }
    ],
    "durationSec": 9.06,
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Nadia"
      },
      {
        "lineIdx": 1,
        "speaker": "Iris"
      }
    ]
  },
  {
    "id": 156,
    "act": "act2_island",
    "speaker": "Maren",
    "line": "I couldn't stand seeing you at the service because it meant Callum wasn't coming back.",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "Wait \u2014 why does this concrete room suddenly smell like pine and warm salt?!",
    "nextOrSilence": -1,
    "conditionalNext": [
      {
        "requiresFlag": "THEO_RESCUED",
        "nextNode": 150
      },
      {
        "requiresFlag": "NADIA_DOUBTED",
        "nextNode": 151
      },
      {
        "requiresFlag": "NADIA_DEFENDED",
        "nextNode": 152
      },
      {
        "nextNode": 49
      }
    ],
    "durationSec": 10.76,
    "glitch": true,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      },
      {
        "lineIdx": 1,
        "speaker": "Nadia"
      }
    ]
  },
  {
    "id": 160,
    "act": "flashback",
    "speaker": "Maren",
    "line": "Stay close this time. Don't leave Mom and me to pack up an empty bedroom.",
    "secondarySpeaker": "Callum",
    "secondaryLine": "Hey... why does your voice sound like you're calling across open water?",
    "nextOrSilence": 56,
    "durationSec": 10.08,
    "finishFlag": "PROMISED_TO_HOLD_ON",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      },
      {
        "lineIdx": 1,
        "speaker": "Callum"
      }
    ]
  },
  {
    "id": 161,
    "act": "flashback",
    "speaker": "Callum",
    "line": "Remember sneaking onto the shingles with Dad's shortwave to catch freighters at midnight?",
    "secondarySpeaker": "Maren",
    "secondaryLine": "You always said the night band sounded lonelier than the ocean.",
    "choices": [
      {
        "label": "GO INLAND, CALLUM.",
        "tone": "brown",
        "nextNode": 163,
        "relDelta": [
          1,
          1,
          1,
          1
        ],
        "setFlag": "CALLUM_SAVED"
      },
      {
        "label": "DON'T SAIL FRIDAY.",
        "tone": "slate",
        "nextNode": 163,
        "relDelta": [
          1,
          0,
          1,
          0
        ],
        "setFlag": "CALLUM_SAVED"
      },
      {
        "label": "STAY AT THE POINT.",
        "tone": "olive",
        "nextNode": 160,
        "relDelta": [
          0,
          0,
          0,
          0
        ]
      }
    ],
    "nextOrSilence": 162,
    "silenceNode": 162,
    "durationSec": 10.46,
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
    "id": 162,
    "act": "flashback",
    "speaker": "Callum",
    "line": "Tell me straight, Maren \u2014 is it selfish if I leave the island behind?",
    "nextOrSilence": 56,
    "durationSec": 5.66,
    "finishFlag": "MAREN_CALM_TONE",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Callum"
      }
    ]
  },
  {
    "id": 163,
    "act": "flashback",
    "speaker": "Maren",
    "line": "And promise me you'll call Nadia before she catches that morning train south.",
    "secondarySpeaker": "Callum",
    "secondaryLine": "I promise. Look out for each other, okay? Even when life gets static.",
    "nextOrSilence": 56,
    "durationSec": 9.74,
    "finishFlag": "CALLUM_SAVED",
    "finishAchievement": "CALLUM_REMEMBERED",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      },
      {
        "lineIdx": 1,
        "speaker": "Callum"
      }
    ]
  },
  {
    "id": 164,
    "act": "flashback",
    "speaker": "Callum",
    "line": "Just promise you won't stop talking to people who care about you, alright?",
    "secondarySpeaker": "Maren",
    "secondaryLine": "...Callum? No, wait, just one more minute\u2014",
    "nextOrSilence": 56,
    "durationSec": 7.7,
    "glitch": true,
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
    "id": 168,
    "act": "act3_vault",
    "speaker": "Toby",
    "line": "Look at that brass wheel humming. Whatever choice you make here, Maren, I'm backing your play.",
    "secondarySpeaker": "Iris",
    "secondaryLine": "Clara's main rig is live! Look at the vacuum needles!",
    "nextOrSilence": 61,
    "durationSec": 9.74,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Toby"
      },
      {
        "lineIdx": 1,
        "speaker": "Iris"
      }
    ]
  },
  {
    "id": 169,
    "act": "act3_vault",
    "speaker": "Toby",
    "line": "Don't shut us out right now, Maren. Not with Nadia pinned straight against that console.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Guys, the pressure dial is pegging past red!",
    "nextOrSilence": 61,
    "durationSec": 8.72,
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
    "id": 170,
    "act": "act3_vault",
    "speaker": "Maren",
    "line": "Toby asked why I paid for an extra seat on the morning boat. Nobody else remembered her name.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Wait, why is there an extra scarf folded on my bench?",
    "nextOrSilence": 64,
    "durationSec": 10.76,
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
    "id": 171,
    "act": "act3_vault",
    "speaker": "Toby",
    "line": "Maren, spin the wheel back! You promised we weren't leaving anyone behind tonight!",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Get on the dawn ferry, Toby. Watch the lighthouse sweep for me.",
    "nextOrSilence": 66,
    "durationSec": 9.4,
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
    "id": 175,
    "act": "act3_vault",
    "speaker": "Maren",
    "line": "Wait \u2014 my phone just buzzed from the ferry landing. A text from Callum.",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "No way... he actually took the mainland fellowship! Look at the morning water!",
    "nextOrSilence": 70,
    "durationSec": 10.08,
    "supernaturalText": "NEW DAWN",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      },
      {
        "lineIdx": 1,
        "speaker": "Nadia"
      }
    ]
  },
  {
    "id": 176,
    "act": "prologue",
    "speaker": "Maren",
    "line": "Sounds like station bleed playing tricks with my own throat. Let's not lose our nerve.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Still gave me goosebumps straight up both arms, though.",
    "nextOrSilence": 74,
    "durationSec": 9.06,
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
    "id": 177,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Hold on \u2014 how could tomorrow's you broadcast onto a dead receiver at Ferry Cove?!",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Because I already lived tonight once... and we don't have to walk into 96.4 again.",
    "nextOrSilence": 74,
    "durationSec": 11.1,
    "finishFlag": "LOOP_WARNED_SELF",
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
    "id": 178,
    "act": "prologue",
    "speaker": "Nadia",
    "line": "Maren? Wait, I just stepped off the pier \u2014 why did my phone play your voice saying don't land?",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Maybe tonight we actually listen to the warning and walk straight back onto the boat.",
    "nextOrSilence": 74,
    "durationSec": 12.46,
    "finishFlag": "LOOP_WARNED_SELF",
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
    "id": 179,
    "act": "prologue",
    "speaker": "Theo",
    "line": "Nobody's going to comment on Maren's ghost warning at 104.7? Okay. Great. Totally normal.",
    "nextOrSilence": 74,
    "durationSec": 5.66,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo"
      }
    ]
  },
  {
    "id": 200,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Funny how quiet a harbor gets once the ferry wakes roll out.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Feels like the whole mainland is on another planet tonight.",
    "nextOrSilence": -1,
    "durationSec": 8.38,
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
    "id": 201,
    "act": "prologue",
    "speaker": "Theo",
    "line": "Watch that old lighthouse lens sweep through the fog. Throws light three miles.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Callum used to time his pier sprints by every fourth sweep.",
    "nextOrSilence": -1,
    "durationSec": 9.06,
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
    "id": 202,
    "act": "act1_caves",
    "speaker": "Toby",
    "line": "Watch the wet slate \u2014 these tide pools look shallow till your boot vanishes.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "If anyone drops my flashlight, we're living down here as cave crabs.",
    "nextOrSilence": -1,
    "durationSec": 9.74,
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
    "id": 203,
    "act": "act1_caves",
    "speaker": "Theo",
    "line": "Hear how long a clap echoes off that vault arch? Weird acoustics.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Almost sounds like someone clapping half a beat too late.",
    "nextOrSilence": -1,
    "durationSec": 8.38,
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
    "id": 204,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Those leaning picture frames outside the museum \u2014 weren't there ferries painted on them earlier?",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Yeah. Every canvas just bleached clean white.",
    "nextOrSilence": -1,
    "durationSec": 8.38,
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
    "id": 205,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Foghorn Plaza smells like copper rain and burnt coffee. Anyone even live out here anymore?",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Off-season population drops to twelve right after Labor Day.",
    "nextOrSilence": -1,
    "durationSec": 9.06,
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
    "id": 206,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Eleven stone arches over fifty feet of mist. Whoever built this bridge hated railings.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Keep near the middle flagstones. The curb stones shift in wet frost.",
    "nextOrSilence": -1,
    "durationSec": 9.74,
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
    "id": 207,
    "act": "act2_island",
    "speaker": "Maren",
    "line": "Look at that open bunker doorway spilling blue light across the concrete deck.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Feels like walking into an old toothache.",
    "nextOrSilence": -1,
    "durationSec": 7.7,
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
    "id": 208,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Pine needles up here smell twice as sharp as down by the pier.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Salt wind's kicking up off the north shelf too.",
    "nextOrSilence": -1,
    "durationSec": 8.38,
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
    "id": 209,
    "act": "act2_island",
    "speaker": "Maren",
    "line": "Look down into that chasm \u2014 white mist swallowing the surf straight below.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Tell me we aren't seriously eyeing a running jump over six feet of drop.",
    "nextOrSilence": -1,
    "durationSec": 10.08,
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
    "id": 210,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Steel lattice tower swaying in salt wind... totally meets modern safety code.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Wait until you hear the guy wires hum in B-flat.",
    "nextOrSilence": -1,
    "durationSec": 8.38,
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
    "id": 211,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "My backpack strap's crusted with rime frost from the ridge trail.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Means the tower transmitter is pulling heat straight out of the air.",
    "nextOrSilence": -1,
    "durationSec": 8.72,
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
    "id": 212,
    "act": "act2_island",
    "speaker": "Iris",
    "line": "Look through those tall bunker windows \u2014 every wave outside is frozen mid-crest.",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "Don't stare at the horizon too long. You start counting frequencies.",
    "nextOrSilence": -1,
    "durationSec": 9.06,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Iris"
      },
      {
        "lineIdx": 1,
        "speaker": "Nadia"
      }
    ]
  },
  {
    "id": 213,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "Clara Vance left tally marks scratched into the brass console legs.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Forty-one notches. One for every name on the Meridian manifest.",
    "nextOrSilence": -1,
    "durationSec": 8.04,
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
    "id": 214,
    "act": "act3_vault",
    "speaker": "Theo",
    "line": "Look at that circular steel vault door. Two tons of riveted iron.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "And it swung wide open the second your memory ended.",
    "nextOrSilence": -1,
    "durationSec": 8.38,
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
    "id": 215,
    "act": "act3_vault",
    "speaker": "Nadia",
    "line": "Those vacuum tubes haven't seen grid power since 1978, yet every filament's glowing.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Clara's counter-carrier rig was waiting for 102.3 MHz.",
    "nextOrSilence": -1,
    "durationSec": 8.04,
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
    "id": 220,
    "act": "act1_caves",
    "speaker": "Meridian",
    "line": "Ninety-four point two. The cavern stone remembers how to split.",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Look at that crimson crack pulsing inside the beam \u2014 now sweep up to 96.4!",
    "nextOrSilence": 221,
    "durationSec": 9.1,
    "supernaturalText": "CRACK WIDE",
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
        "speaker": "Toby"
      }
    ]
  },
  {
    "id": 221,
    "act": "act1_caves",
    "speaker": "Theo",
    "line": "My compass needle is spinning backward into the puddle! Lock 96.4 MHz right now!",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Holding the dial steady \u2014 almost there!",
    "nextOrSilence": -1,
    "durationSec": 7.78,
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
    "id": 222,
    "act": "act1_caves",
    "speaker": "Maren",
    "line": "There's a faint pale-gold triangle floating over the water. Try 94.2 MHz first.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Sweep up gently till the crimson crack catches.",
    "nextOrSilence": -1,
    "durationSec": 7.78,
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
    "id": 223,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Wait \u2014 didn't we just walk past that third bridge lamp ten seconds ago?!",
    "secondarySpeaker": "Maren",
    "secondaryLine": "The whole viaduct just snapped us backward. Open the radio while we walk.",
    "nextOrSilence": 224,
    "durationSec": 9.76,
    "supernaturalText": "LOOPING",
    "glitch": true,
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
    "id": 224,
    "act": "act2_island",
    "speaker": "Theo",
    "line": "The frequency anchor is sitting at 98.9 MHz! Hold it live as you cross the span!",
    "nextOrSilence": -1,
    "durationSec": 6.13,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Theo",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 225,
    "act": "act2_island",
    "speaker": "Maren",
    "line": "Twice in a row! We're stuck inside a tape loop unless we hold 98.9 MHz crossing the gap!",
    "secondarySpeaker": "Toby",
    "secondaryLine": "Tune 98.9 on the move \u2014 right over the middle flagstones!",
    "nextOrSilence": -1,
    "durationSec": 10.42,
    "supernaturalText": "REPEAT",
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
    "id": 226,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "That emerald burst popped it! Wait \u2014 our shadows are pointing forward again!",
    "secondarySpeaker": "Maren",
    "secondaryLine": "98.9 broke the viaduct loop cleanly.",
    "nextOrSilence": 227,
    "durationSec": 7.12,
    "finishFlag": "VIADUCT_LOOP_BROKEN",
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
    "id": 227,
    "act": "act2_island",
    "speaker": "Maren",
    "line": "Bunker steel door's just right on the deck, and Pine Ridge climbs past it.",
    "nextOrSilence": -1,
    "durationSec": 5.47,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 228,
    "act": "act2_island",
    "speaker": "Iris",
    "line": "Clara's 1947 magnetic reel deck is still threaded! Match her anomaly phase around 0.62!",
    "secondarySpeaker": "Nadia",
    "secondaryLine": "Scrub left or right until both oscillograph waves lock together.",
    "nextOrSilence": -1,
    "durationSec": 8.77,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Iris"
      },
      {
        "lineIdx": 1,
        "speaker": "Nadia"
      }
    ]
  },
  {
    "id": 229,
    "act": "act2_island",
    "speaker": "Clara",
    "line": "Phase drift narrowing... steady the left reel just past center.",
    "nextOrSilence": -1,
    "durationSec": 4.15,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Clara",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 230,
    "act": "act2_island",
    "speaker": "Clara",
    "line": "1947 carrier harmonic aligned. Keepers Vault below Foghorn Plaza is unlatched.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Wait \u2014 did everyone feel that heavy steel bolt drop beneath the island?",
    "nextOrSilence": -1,
    "durationSec": 8.77,
    "finishFlag": "VAULT_UNLOCKED",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Clara",
        "radioFilter": true
      },
      {
        "lineIdx": 1,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 231,
    "act": "act2_island",
    "speaker": "Iris",
    "line": "Lost track sync when the reel spun clear. Step back up to the console anytime to retry.",
    "nextOrSilence": -1,
    "durationSec": 6.46,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Iris"
      }
    ]
  },
  {
    "id": 232,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Sparks cleared the sea mist ten feet up! Almost feels like an ordinary beach weekend.",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Best three bucks I ever spent on dry cedar kindling.",
    "nextOrSilence": 233,
    "durationSec": 9.1,
    "finishFlag": "BONFIRE_LIT",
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
    "id": 233,
    "act": "prologue",
    "speaker": "Maren",
    "line": "For five quiet seconds, the harbor tide actually sounds peaceful.",
    "nextOrSilence": -1,
    "durationSec": 4.15,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 234,
    "act": "prologue",
    "speaker": "Toby",
    "line": "Four clean skips across black glass! Beat THAT, Theo!",
    "secondarySpeaker": "Theo",
    "secondaryLine": "Mine sank on skip two because somebody handed me a cube-shaped rock!",
    "nextOrSilence": 235,
    "durationSec": 7.78,
    "finishFlag": "ROCK_SKIPPED",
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
    "id": 235,
    "act": "prologue",
    "speaker": "Maren",
    "line": "Five skips straight into the fog bank. Callum taught me the wrist flick.",
    "nextOrSilence": -1,
    "durationSec": 5.14,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 236,
    "act": "act2_island",
    "speaker": "Toby",
    "line": "Watch your grip on the wet rungs \u2014 salt rust eats iron cleats fast up on this bluff.",
    "secondarySpeaker": "Maren",
    "secondaryLine": "Almost at the top shelf. Tower light's right above us.",
    "nextOrSilence": -1,
    "durationSec": 10.09,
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
    "id": 237,
    "act": "act2_island",
    "speaker": "Nadia",
    "line": "GET OUT OF MY VOICE! Why are the concrete walls turning blood red?!",
    "secondarySpeaker": "Iris",
    "secondaryLine": "Maren, tune 98.9 MHz immediately before the reflection pulls her under!",
    "nextOrSilence": -1,
    "durationSec": 8.77,
    "supernaturalText": "OUR VOICE",
    "radioPipSpeaker": "Nadia",
    "glitch": true,
    "finishFlag": "BUNKER_POSSESSED",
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
    "id": 238,
    "act": "act3_vault",
    "speaker": "Clara",
    "line": "An inverted emerald void floating above the spirit pillars. Dial 102.3 MHz.",
    "nextOrSilence": -1,
    "durationSec": 4.81,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Clara",
        "radioFilter": true
      }
    ]
  },
  {
    "id": 239,
    "act": "epilogue",
    "speaker": "Maren",
    "line": "Morning sun hits every Polaroid spread across my wooden desk. Looking back at Breakwater Point...",
    "choices": [
      {
        "label": "IT TOOK TOO MUCH.",
        "tone": "olive",
        "nextNode": 240,
        "relDelta": [
          -1,
          0,
          -1,
          0
        ],
        "setFlag": "EPILOGUE_REFLECTED"
      },
      {
        "label": "WE STILL HAVE QUESTIONS.",
        "tone": "slate",
        "nextNode": 241,
        "relDelta": [
          0,
          1,
          0,
          1
        ],
        "setFlag": "EPILOGUE_REFLECTED"
      },
      {
        "label": "WE SURVIVED TOGETHER.",
        "tone": "brown",
        "nextNode": 242,
        "relDelta": [
          2,
          2,
          2,
          2
        ],
        "setFlag": "EPILOGUE_REFLECTED"
      }
    ],
    "nextOrSilence": 243,
    "silenceNode": 243,
    "durationSec": 7.1,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 240,
    "act": "epilogue",
    "speaker": "Maren",
    "line": "Salt never really washes out of old wool coats. Some doors on that rock should stay bolted.",
    "nextOrSilence": 244,
    "durationSec": 6.46,
    "finishFlag": "EPILOGUE_REFLECTED",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 241,
    "act": "epilogue",
    "speaker": "Maren",
    "line": "Forty-one sailors, three carrier bands, and a brother either home or missed. Keep watching the dial.",
    "nextOrSilence": 244,
    "durationSec": 6.13,
    "finishFlag": "EPILOGUE_REFLECTED",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 242,
    "act": "epilogue",
    "speaker": "Maren",
    "line": "Maybe surviving a haunted night just means choosing who sits beside you on the boat home.",
    "nextOrSilence": 244,
    "durationSec": 6.13,
    "finishFlag": "EPILOGUE_REFLECTED",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 243,
    "act": "epilogue",
    "speaker": "Maren",
    "line": "No grand speech left. Just morning gulls outside and quiet magnetic tape.",
    "nextOrSilence": 244,
    "durationSec": 4.81,
    "finishFlag": "EPILOGUE_REFLECTED",
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Maren"
      }
    ]
  },
  {
    "id": 244,
    "act": "epilogue",
    "speaker": "Radio",
    "line": "Wait... why is my pocket dial still glowing 102.3 MHz inside the desk drawer?",
    "nextOrSilence": -1,
    "durationSec": 5.47,
    "audioLines": [
      {
        "lineIdx": 0,
        "speaker": "Radio",
        "radioFilter": true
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

export function buildEpilogueCards(
  flags: Record<string, boolean>,
  affinity: [number, number, number, number],
  loopCount: number,
): EpiloguePolaroidCard[] {
  const has = (k: string): boolean => Boolean(flags[k]);
  const [, theoAff, nadiaAff, irisAff] = affinity;

  const tobyCard: EpiloguePolaroidCard = {
    speaker: 'Toby',
    name: 'Toby',
    title: has('TOBY_TRUSTED')
      ? 'New Brother, Real Friend'
      : has('TOBY_FRICTION')
        ? 'Guarded Peace'
        : 'Steady Backup',
    summary: has('ENDING_SACRIFICE_MAREN')
      ? 'Still keeps Maren’s spare jacket folded by the ferry pier every Sunday.'
      : has('TOBY_TRUSTED')
        ? 'Helped unpack Callum’s shelf back home — finally feels like family.'
        : 'Kept everyone moving across the island even when the silence stung.',
    photo: 'assets/photos/photo_01.webp',
    angleDeg: -4.5,
  };

  const theoCard: EpiloguePolaroidCard = {
    speaker: 'Theo',
    name: 'Theo',
    title: has('THEO_RESCUED') ? 'Out of the 92.7 Loop' : 'Shaken Signal',
    summary: theoAff >= 2
      ? 'Dropped his broken watch in the harbor and asked Iris out on the ride home.'
      : 'Still checks every hallway radio twice before going to sleep.',
    photo: 'assets/photos/photo_05.webp',
    angleDeg: 3.2,
  };

  const nadiaCard: EpiloguePolaroidCard = {
    speaker: 'Nadia',
    name: 'Nadia',
    title: has('ENDING_BARGAIN_NADIA_LOST')
      ? 'Erased in the Vault'
      : nadiaAff >= 2
        ? 'Past the Grief'
        : 'Long Road Back',
    summary: has('ENDING_BARGAIN_NADIA_LOST')
      ? 'Only Maren still sees the missing face along the breakwater railing.'
      : has('NADIA_DEFENDED')
        ? 'Handed over Callum’s tide notebook and stayed to rebuild trust.'
        : 'Made it off the rock safely, though winter memories still ache.',
    photo: 'assets/photos/photo_04.webp',
    angleDeg: -2.8,
  };

  const irisCard: EpiloguePolaroidCard = {
    speaker: 'Iris',
    name: 'Iris',
    title: has('TAPE_SYNCED') ? 'Archive Witness' : 'Sharp Sketchbook',
    summary: irisAff >= 2
      ? 'Sketched Clara Vance’s brass rig from memory and kept Theo laughing.'
      : 'Quietly locked away every coastal frequency chart before leaving port.',
    photo: 'assets/photos/photo_02.webp',
    angleDeg: 4.4,
  };

  const callumCard: EpiloguePolaroidCard = {
    speaker: 'Callum',
    name: 'Callum',
    title: has('CALLUM_SAVED') ? 'Alive — Mainland Fellowship' : 'Echo by the Pier',
    summary: has('CALLUM_SAVED')
      ? 'Texted Maren from the inland lab Monday morning before the storm rolled in.'
      : 'His ferry lantern still flickers faintly whenever fog wraps the point.',
    photo: 'assets/photos/photo_06.webp',
    angleDeg: -3.5,
  };

  const marenCard: EpiloguePolaroidCard = {
    speaker: 'Maren',
    name: 'Maren',
    title: has('LOOP_WARNED_SELF') && loopCount > 0
      ? 'Cycle Broken'
      : has('ENDING_SACRIFICE_MAREN')
        ? 'Vault Keeper'
        : has('ENDING_RELEASE_ALL_SAVED')
          ? 'Clear Frequency'
          : 'The Survivor',
    summary: has('ENDING_SACRIFICE_MAREN')
      ? 'Sealed the bulkhead behind them so all of her friends could sail toward dawn.'
      : has('ENDING_RELEASE_ALL_SAVED')
        ? 'Set 41 lost Meridian sailors free on 102.3 MHz and caught the morning ferry.'
        : 'Carried the weight of what happened below the museum onto the morning dock.',
    photo: 'assets/photos/photo_07.webp',
    angleDeg: 2.1,
  };

  return [tobyCard, theoCard, nadiaCard, irisCard, callumCard, marenCard];
}
