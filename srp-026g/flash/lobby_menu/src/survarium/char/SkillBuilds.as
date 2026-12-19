package survarium.char
{
   import flash.display.DisplayObject;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.geom.Rectangle;
   import flash.utils.getDefinitionByName;
   import flash.utils.getTimer;
   import survarium.data.LocalizationData;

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

      // By build, the ranks it bought with armour sets' skill points (set-skill-points.md), {skill id:
      // points}, from the list's `T;` rows.
      private static var _setRanks:Array = [{},{},{},{},{}];

      // The active loadout's set skill points, by tree (a skill id's hundreds): {points, kits, set,
      // excluded: {skill id: true} for the skills they do not buy}, from the list's `P;` row.
      private static var _pools:Object = {};

      // The skills trees' tab names by tree: the exe's (0x224828, data.md).
      private static const TREE_NAMES:Array = ["st_shooting_skills_label","st_physical_skills_label","st_survival_skills_label","st_engineering_skills_label","st_anomaly_skills_label"];

      // An icon picked and not answered: {build, skill, at}; null for none.
      private static var _iconAsked:Object = null;

      // The tree's skills by id, as the exe gives them (CharWindow.fillSkillsProperties): their
      // rows and the stock trees' icon frames.
      private static var _skills:Object = {};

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

      // The ranks `build` bought with sets' skill points, {skill id: points}.
      public static function setRanks(build:int) : Object
      {
         return build >= 0 && build < COUNT && _setRanks[build] != null ? _setRanks[build] : {};
      }

      // The set skill points of tree `tree` (a skill id's hundreds) the active loadout's kits have:
      // {points, kits, set, excluded}; null for none.
      public static function pool(tree:int) : Object
      {
         return _pools[String(tree)] != undefined ? _pools[String(tree)] : null;
      }

      // Tree `tree`'s tab name, localized.
      public static function treeName(tree:int) : String
      {
         return tree >= 1 && tree <= TREE_NAMES.length ? LocalizationData.getName(TREE_NAMES[tree - 1]) : "";
      }

      // The skill whose icon stands for tree `tree`: its first by id; 0 before the exe gave the tree.
      public static function treeSkill(tree:int) : int
      {
         var first:int = 0;
         for(var id:String in _skills)
         {
            if(int(int(id) / 100) == tree && (first == 0 || int(id) < first))
            {
               first = int(id);
            }
         }
         return first;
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

      public static function recordSkill(prop:Object) : void
      {
         _skills[int(prop.id)] = prop;
      }

      // The skill whose icon names `build`: the player's pick, else its most-ranked skill (of two
      // alike the deeper row's, then the lower id); 0: none (no ranks).
      public static function iconSkill(build:int) : int
      {
         var picked:int = icon(build);
         if(picked > 0)
         {
            return picked;
         }
         var best:int = 0;
         var bestPoints:int = 0;
         var bestRow:int = 0;
         var held:Object = ranks(build);
         for(var id:String in held)
         {
            var points:int = int(held[id]);
            var prop:Object = _skills[int(id)];
            var row:int = prop != null ? int(prop.row) : 0;
            if(points > bestPoints || points == bestPoints && (row > bestRow || row == bestRow && int(id) < best))
            {
               best = int(id);
               bestPoints = points;
               bestRow = row;
            }
         }
         return best;
      }

      // The icon that names `build` at `size` (the skills window's build tabs, the loadout list),
      // centred on its origin; null for a build with no ranks and no pick.
      public static function buildIcon(build:int, size:Number) : DisplayObject
      {
         var skill:int = iconSkill(build);
         return skill > 0 ? skillIcon(skill,size) : null;
      }

      // A skill's icon at `size`, centred on its origin: our trees' own (SkillIcon069), else the
      // stock trees' symbol at the skill's frames, as the tree's renderers draw them; null for a
      // skill the exe has not given.
      public static function skillIcon(skill:int, size:Number) : DisplayObject
      {
         var icon069:SkillIcon069 = new SkillIcon069();
         if(icon069.show(skill))
         {
            icon069.scaleX = icon069.scaleY = size / 34;
            return icon069;
         }
         var prop:Object = _skills[skill];
         if(prop == null)
         {
            return null;
         }
         var Perk:Class = getDefinitionByName("PerkIconContainer") as Class;
         var perk:MovieClip = new Perk() as MovieClip;
         perk.gotoAndStop(int(prop.branch) + 1);
         perk.icons.gotoAndStop(int(prop.icon) + 1);
         var box:Rectangle = perk.getBounds(perk);
         var scale:Number = size / Math.max(box.width,box.height);
         perk.scaleX = perk.scaleY = scale;
         perk.x = -(box.x + box.width / 2) * scale;
         perk.y = -(box.y + box.height / 2) * scale;
         var holder:Sprite = new Sprite();
         holder.addChild(perk);
         return holder;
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

      // `S;<build>;<icon>;<skill>.<points>,...` rows of a list, a long build in several rows, its
      // `T;<build>;<skill>.<points>,...` rows (the ranks bought with sets' skill points) and its
      // `P;` row (the active loadout's set skill points): {ranks: by build {skill: points}, setRanks:
      // the same of the set ranks, pools: by tree, icons: by build the skill whose icon names it, 0 none}.
      public static function parseRows(rows:Array) : Object
      {
         var builds:Array = [];
         var sets:Array = [];
         var icons:Array = [0,0,0,0,0];
         var pools:Object = {};
         for(var b:int = 0; b < COUNT; b++)
         {
            builds.push({});
            sets.push({});
         }
         for each(var row:String in rows)
         {
            var f:Array = row.split(";");
            if(f[0] == "P")
            {
               // `P;<tree>:<points>:<kits>:<set>:<skill> <skill> ...,...`
               for each(var given:String in f.length > 1 && f[1] != "" ? String(f[1]).split(",") : [])
               {
                  var p:Array = given.split(":");
                  var excluded:Object = {};
                  for each(var skill:String in p.length > 4 && p[4] != "" ? String(p[4]).split(" ") : [])
                  {
                     excluded[String(int(skill))] = true;
                  }
                  pools[String(int(p[0]))] = {points:int(p[1]),kits:int(p[2]),set:String(p[3]),excluded:excluded};
               }
               continue;
            }
            var at:int = int(f[1]) - 1;
            var set:Boolean = f[0] == "T";
            if(f[0] != "S" && !set || at < 0 || at >= COUNT || f.length < (set ? 3 : 4))
            {
               continue;
            }
            if(!set)
            {
               icons[at] = int(f[2]);
            }
            var held:String = set ? f[2] : f[3];
            if(held == "")
            {
               continue;
            }
            for each(var entry:String in held.split(","))
            {
               var pair:Array = entry.split(".");
               if(pair.length == 2)
               {
                  (set ? sets : builds)[at][String(int(pair[0]))] = int(pair[1]);
               }
            }
         }
         return {
            "ranks":builds,
            "setRanks":sets,
            "pools":pools,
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
         _setRanks = builds.setRanks;
         _pools = builds.pools;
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
