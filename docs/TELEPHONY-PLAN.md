# Telephony plan

Contacts, the phone application, SIMs and calls. Nothing here is built yet. As of 2 January 2027.

## How Android does it

A call passes through these layers, from the screen down:

| Layer | What it does |
|---|---|
| Phone application (dialer) | Dial pad, call log and the screen during a call. It only shows and controls calls: it implements [`InCallService`](https://developer.android.com/develop/connectivity/telecom) and cannot place one by itself |
| Telecom | The switchboard: holds every call and its state, whether from a SIM or an internet calling application, and routes sound |
| Telephony | The `ConnectionService` for carrier calls, and everything about SIMs and the mobile network |
| [Radio interface](https://source.android.com/docs/core/connect/ril) | Requests go down to the vendor's code and answers, with unasked reports such as "ringing", come up |
| Radio HAL | Split into [modules](https://android.googlesource.com/platform/hardware/interfaces/+/refs/heads/main/radio/aidl/android/hardware/radio/): `voice`, `sim`, `network`, `data`, `messaging`, `modem`, `config`, `ims`, `sap` |
| Modem | A processor of its own that talks to the mobile network |

Lessons to keep:

- The dialer has no power to call. A system service does, and asks for the `CALL_PHONE` permission
  of anyone who wants a call placed.
- Emergency calls work from the lock screen, and without a SIM.
- The call log and contacts are data behind their own permissions, apart from the dialer.

On ordinary Linux the part below Telephony is usually
[ModemManager](https://www.freedesktop.org/software/ModemManager/api/latest/ref-dbus.html), which
has objects for modems, voice, calls, SIMs and messages. It needs D-Bus and brings a lot with it.

## A call, step by step

From Telecom's timeline of a test call on a current Android phone, over IMS (calls over LTE or
Wi-Fi). Times are from the moment the call was made.

| At | State | What happened |
|---|---|---|
| 0.0 s | Created | The dialer asked for a call, on a SIM |
| 0.0 s | Connecting | Telecom chose the telephony service; sound went to the earpiece |
| 0.6 s | Dialling | The network was ringing the other end |
| 10.0 s | Active | Answered. Only now could it be put on hold |
| 32.9 s, 34.0 s | On hold | Asked for, and in force 1.1 s later |
| 40.6 s, 41.8 s | Active | Resumed, 1.2 s after asking |
| 47.5 s, 48.0 s | Disconnected | Hung up, with the cause: this end or the other |

What this asks of `rd-telephonyd`:

- A request and its result are apart in time, so there are states for connecting and
  disconnecting, and the screen must not claim a hold before the network confirms it.
- What a call can do (hold, mute) changes during it, and is reported, not assumed.
- Every ending carries a cause.
- An incoming call is checked before it rings: blocked numbers, Do Not Disturb, and any screening
  application.

## An incoming call, and a switch to video

From a second test call on the same phone. Times are from when the call reached the phone.

| At | State | What happened |
|---|---|---|
| 0.0 s | Created | The telephony service reported a call |
| 0.1 s to 1.2 s | Checks | Do Not Disturb, blocked numbers, then a screening application, which took most of it |
| 1.2 s | Ringing | Ringer and flash started |
| 11.1 s, 11.3 s | Answered, active | Answer was pressed; sound in the earpiece |
| 32.1 s to 38.0 s | Held and resumed | About 0.6 s each way |
| 43.2 s | Video asked for | The call went on as audio while the other end decided |
| 53.2 s | Video | Accepted 10 s later; sound moved to the speaker by itself |
| 74.7 s to 83.8 s | Held and resumed | Hold works in a video call too |
| 87.5 s, 87.9 s | Disconnected | Hung up on this phone |

Video calling is a request the other end accepts or refuses, not a new call. It needs the camera,
video codecs and IMS, so it comes after voice calls. The call state should leave room for it.

## What to build here

| Part | Android's | Does |
|---|---|---|
| `rd-contactsd` | Contacts provider | Keeps contacts and the call log; applications need a permission |
| `rd-contacts` | Contacts | The phone book: list, search, add, edit, delete, import and export as vCard |
| `rd-telephonyd` | Telecom and Telephony | SIM state and PIN, operator and signal, calls and their states, emergency numbers |
| `rd-phone` | Dialer | Dial pad, recent calls, the screen during a call, incoming calls |
| Modem in `rd-hal` | Radio HAL | One interface, with a backend for each kind of modem |

### The simulated modem

There is no phone, so the first modem is a program on the computer running QEMU, reached over a
serial port. It speaks AT commands, the standard text protocol of modems (3GPP TS 27.007): `ATD` to
dial, `ATA` to answer, `ATH` to hang up, `RING` and `+CLIP` for an incoming call, `+CPIN` for the
SIM's PIN, `+COPS` and `+CSQ` for operator and signal. Boot tests tell it to ring, to refuse, to
drop the signal or to take the SIM out.

A real phone most likely needs a second backend, as many modems speak QMI or MBIM and not AT. A
Qualcomm one needs QMI.

## Steps

| Step | Contents | Needs a phone |
|---|---|---|
| 1 | Contacts service and the Contacts application, with the permission | No |
| 2 | Simulated modem, `rd-telephonyd`: two SIM slots, PIN, operator, signal in the status bar | No |
| 3 | Calls: dial, answer, reject, hang up, hold; ringing over the lock screen; missed call notification; call log | No |
| 4 | Phone application; contact names on calls; airplane mode switches the modem off; mobile data becomes the modem's | No |
| 5 | Emergency calls, SMS | No |
| 6 | A real modem and real call sound | Yes |

Two SIMs are in the design from the start: every call, message and signal belongs to a slot. A
current Qualcomm phone, looked at for reference, runs a separate radio interface for each, and
carries calls over LTE through Qualcomm's own closed services.

## What simulation will not show

These decide which first phone to choose, and none can be tried in QEMU:

- **Voice over LTE.** Some networks have no 2G or 3G at all, Jio in India among them. On those a
  call needs IMS over LTE, which is a large job of its own and has little open-source support.
  This is the biggest risk to "calling works properly".
- **Call sound** usually goes between the modem and the audio chip without passing the main
  processor, and is set up differently on each phone.
- **Modem firmware and drivers** are the vendor's, and are often written for Android's radio HAL
  only.
- **Certification** for emergency calls and for use on a carrier's network.

## To decide

- Whether this moves ahead of the rest of 0.9 and 0.10. The roadmap has telephony in 0.11.
- Which mobile network the first real phone must work on.
