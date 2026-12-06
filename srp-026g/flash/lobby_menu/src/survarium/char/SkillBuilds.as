package survarium.char
{
   import flash.utils.getTimer;

   // The account's skill builds (skill-loadouts.md): each build's ranks and the active loadout's
   // build, from srp's presets list (LocalPlayerProfile.takePresets), and the build the skills
   // window shows: the active loadout's, or the one clicked until the server answers it (the
   // lobby's prediction, lobby-prediction.md). Builds are numbered from 0 here, from 1 on the wire.
   public class SkillBuilds
   {
      public static const COUNT:int = 5;

      // What the list's header says of a build request it answers: set, refused.
      public static const SET:int = 7;

      public static const REFUSED:int = 8;

      // What it says of an icon request: set, refused.
      public static const ICON_SET:int = 9;

      public static const ICON_REFUSED:int = 10;

      // A click with no answer in this time (a lost answer) is the active loadout's build again.
      private static const PENDING_MS:int = 5000;

      // By build, {skill id: points}; null until the first list.
      private static var _ranks:Array = null;

      // The active loadout's build.
      private static var _active:int = 0;

      // The build clicked and not answered: {build, at}; null for none.
      private static var _asked:Object = null;

      // By build, the skill whose icon names it (0: none picked), from the list.
      private static var _icons:Array = [0,0,0,0,0];

      // An icon picked and not answered: {build, skill, at}; null for none.
      private static var _iconAsked:Object = null;

      // The skills window: called with true when it must draw the shown build's ranks itself (a
      // refusal, a lost answer), with false when its tabs alone change (the exe's skills follow).
      public static var changed:Function = null;

      // The panel's request for build n (LocalPlayerProfile.askSkillBuild).
      public static var ask:Function = null;

      // The panel's request naming build n by skill s's icon (LocalPlayerProfile.askSkillIcon).
      public static var askIcon:Function = null;

      public function SkillBuilds()
      {
         super();
      }

      public static function get known() : Boolean
      {
         return _ranks != null;
      }

      // The build the skills window shows.
      public static function shown() : int
      {
         return _asked != null ? int(_asked.build) : _active;
      }

      public static function ranks(build:int) : Object
      {
         return _ranks != null && _ranks[build] != null ? _ranks[build] : {};
      }

      // The skill whose icon names `build` (0: none picked): the one picked while unanswered.
      public static function icon(build:int) : int
      {
         if(_iconAsked != null && int(_iconAsked.build) == build)
         {
            return int(_iconAsked.skill);
         }
         return build >= 0 && build < COUNT ? int(_icons[build]) : 0;
      }

      // A pick in the icon picker: shown at once and asked (skill 0: none, the most-ranked one's).
      public static function pickIcon(build:int, skill:int) : void
      {
         if(_ranks == null || build < 0 || build >= COUNT || skill == icon(build))
         {
            return;
         }
         _iconAsked = {
            "build":build,
            "skill":skill,
            "at":getTimer()
         };
         if(askIcon != null)
         {
            askIcon(build,skill);
         }
      }

      public static function spent(build:int) : int
      {
         var sum:int = 0;
         var held:Object = ranks(build);
         for(var id:String in held)
         {
            sum += int(held[id]);
         }
         return sum;
      }

      // A build tab clicked: shown at once and asked. False: nothing to do (not known yet, the
      // build shown already).
      public static function choose(build:int) : Boolean
      {
         if(_ranks == null || build < 0 || build >= COUNT || build == shown())
         {
            return false;
         }
         _asked = {
            "build":build,
            "at":getTimer()
         };
         if(ask != null)
         {
            ask(build);
         }
         return true;
      }

      // `S;<build>;<icon>;<skill>.<points>,...` rows of a list, a long build in several rows:
      // {ranks: by build {skill: points}, icons: by build the skill whose icon names it, 0 none}.
      public static function parseRows(rows:Array) : Object
      {
         var builds:Array = [];
         var icons:Array = [0,0,0,0,0];
         for(var b:int = 0; b < COUNT; b++)
         {
            builds.push({});
         }
         for each(var row:String in rows)
         {
            var f:Array = row.split(";");
            var at:int = int(f[1]) - 1;
            if(f[0] != "S" || at < 0 || at >= COUNT || f.length < 4)
            {
               continue;
            }
            icons[at] = int(f[2]);
            if(f[3] == "")
            {
               continue;
            }
            for each(var entry:String in String(f[3]).split(","))
            {
               var pair:Array = entry.split(".");
               if(pair.length == 2)
               {
                  builds[at][String(int(pair[0]))] = int(pair[1]);
               }
            }
         }
         return {
            "ranks":builds,
            "icons":icons
         };
      }

      // A presets list: `builds` (parseRows), the active loadout's build, and what the list
      // answers (`done`, the header's; `asked`, the build it names).
      public static function take(builds:Object, active:int, done:int, asked:int) : void
      {
         var redraw:Boolean = false;
         _ranks = builds.ranks;
         _icons = builds.icons;
         if(_iconAsked != null)
         {
            var iconAnswered:Boolean = (done == ICON_SET || done == ICON_REFUSED) && asked == int(_iconAsked.build);
            if(iconAnswered || getTimer() - int(_iconAsked.at) > PENDING_MS)
            {
               _iconAsked = null;
            }
         }
         _active = active >= 0 && active < COUNT ? active : 0;
         if(_asked != null)
         {
            var answered:Boolean = (done == SET || done == REFUSED) && asked == int(_asked.build);
            var lost:Boolean = getTimer() - int(_asked.at) > PENDING_MS;
            if(answered || lost)
            {
               // Refused or lost: the window shows the active loadout's build, which it draws.
               redraw = done == REFUSED || (lost && !answered) || _active != int(_asked.build);
               _asked = null;
            }
         }
         if(changed != null)
         {
            changed(redraw);
         }
      }
   }
}
