#!/usr/bin/env python3
"""A widget that is asked again and again: it prints one picture and ends."""

import datetime
import json
import os
import urllib.parse
import urllib.request

ICONS = [(0, "sunny", "Clear"), (2, "partly_cloudy_day", "Some clouds"), (3, "cloud", "Clouds"), (48, "foggy", "Fog"),
         (67, "rainy", "Rain"), (77, "weather_snowy", "Snow"), (82, "rainy", "Showers"), (86, "weather_snowy", "Snow"), (99, "thunderstorm", "Storm")]


def get(address, **asked):
    with urllib.request.urlopen(address + "?" + urllib.parse.urlencode(asked), timeout=15) as answer:
        return json.load(answer)


def sky(code):
    return next(((icon, name) for most, icon, name in ICONS if code <= most), ("cloud", ""))


def picture(city):
    if not city:
        return {"title": "Weather", "items": [{"type": "text", "text": "Choose a city in the edit mode", "tone": "dim"}]}
    found = get("https://geocoding-api.open-meteo.com/v1/search", name=city, count=1, language="ru" if any("а" <= c <= "я" for c in city.lower()) else "en")
    place = found["results"][0]
    told = get("https://api.open-meteo.com/v1/forecast", latitude=place["latitude"], longitude=place["longitude"], timezone="auto", forecast_days=4,
               current="temperature_2m,weather_code,wind_speed_10m", daily="weather_code,temperature_2m_max,temperature_2m_min")
    now, days = told["current"], told["daily"]
    icon, name = sky(now["weather_code"])
    items = [
        {"type": "row", "items": [
            {"type": "icon", "icon": icon, "size": "huge", "tone": "accent"},
            {"type": "text", "text": f"{now['temperature_2m']:.0f}°", "size": "huge", "align": "right"},
        ]},
        {"type": "pair", "left": name, "right": f"{now['wind_speed_10m']:.0f} km/h"},
        {"type": "rule"},
    ]
    for day, code, low, high in list(zip(days["time"], days["weather_code"], days["temperature_2m_min"], days["temperature_2m_max"]))[1:]:
        items.append({"type": "pair", "left": datetime.date.fromisoformat(day).strftime("%a") + "  " + sky(code)[1], "right": f"{low:.0f}° … {high:.0f}°"})
    return {"title": city, "items": items}


try:
    print(json.dumps(picture(os.environ.get("CHILI_SETTING_CITY", ""))))
except (OSError, KeyError, IndexError) as error:
    print(json.dumps({"title": "Weather", "items": [{"type": "text", "text": f"No forecast: {error}", "tone": "error"}]}))
