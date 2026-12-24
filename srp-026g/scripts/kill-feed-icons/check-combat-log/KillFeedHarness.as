package
{
   import flash.display.Bitmap;
   import flash.display.DisplayObject;
   import flash.display.Loader;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.UncaughtErrorEvent;
   import flash.geom.Rectangle;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;
   import flash.system.fscommand;
   import flash.utils.getQualifiedClassName;

   // Feeds the hud movie's own kill feed (SrvCombatLogList, with its timeline symbols) every kind of
   // row the exe sends, then checks that a row added after they have all expired stays on screen,
   // then the weapon icon each icon number shows.
   // Prints "KF ..." lines (trace) and ends with "KF RESULT pass" or "KF RESULT fail: ...".
   public class KillFeedHarness extends Sprite
   {
      // A kill by a battery strike (exe patch 143; CombatLogItem.BATTERY_ICON).
      private static const BATTERY_ICON:int = 200;

      private var loader:Loader = new Loader();

      private var list:MovieClip;

      private var base:int;

      private var frame:int = 0;

      private var failures:Array = [];

      public function KillFeedHarness()
      {
         var movie:String = loaderInfo.parameters.movie || "hud.swf";
         loader.contentLoaderInfo.addEventListener(Event.INIT,this.loaded);
         loader.contentLoaderInfo.addEventListener("ioError",function(e:Event):void
         {
            finish("fail: " + e);
         });
         // the hud's own root fails outside the game (no exe): only its classes are used
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void
         {
            e.preventDefault();
         });
         loader.load(new URLRequest(movie),new LoaderContext(false,new ApplicationDomain()));
      }

      // action: 1 kill, 2 suicide, 3 found; the exe's patch 67 flags; extra: the cause icon
      private static function row(action:int, wall:int, ricochet:int, pain:int, extra:int = 0) : Object
      {
         return {
            action_id:action,
            who_name:"killer",
            victim_name:"victim",
            object_icon:3,
            extra_icon:extra,
            mastery_icon:0,
            who_team:0,
            victim_team:1,
            penetration_icon:wall,
            ricochet_icon:ricochet,
            pain_icon:pain
         };
      }

      private function rows() : int
      {
         return list.numChildren - base;
      }

      private function add(name:String, data:Object, mayThrow:Boolean = false) : void
      {
         try
         {
            list.addItem(data);
            trace("KF add " + name + ": ok, rows " + rows());
         }
         catch(e:Error)
         {
            trace("KF add " + name + ": threw " + e.message);
            if(!mayThrow)
            {
               failures.push(name + " threw " + e.message);
            }
         }
      }

      private function loaded(e:Event) : void
      {
         var ListClass:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("SrvCombatLogList") as Class;
         list = new ListClass() as MovieClip;
         base = list.numChildren;
         addChild(list);
         addEventListener(Event.ENTER_FRAME,this.tick);
      }

      private function tick(e:Event) : void
      {
         frame++;
         if(frame == 1)
         {
            add("kill",row(1,0,0,0));
            add("kill headshot",row(1,0,0,0,1));
            add("kill wall",row(1,1,0,0));
            add("kill ricochet",row(1,0,1,0));
            add("kill wall pain",row(1,1,0,1));
            add("kill ricochet pain headshot",row(1,0,1,1,1));
            add("suicide",row(2,0,0,0,2));
            add("suicide pain",row(2,0,0,1,2));
            add("found",row(3,0,0,0));
            nobodysTrap();
            if(rows() != 10)
            {
               failures.push("10 rows added, " + rows() + " in the list");
            }
         }
         else if(frame == 130)
         {
            // a row whose data throws (no name): the list must not be left with a stray renderer
            var bad:Object = row(1,0,0,0);
            bad.who_name = null;
            add("a row whose data throws",bad,true);
         }
         else if(frame == 300)
         {
            // every row above has run its 120 frames: a new one stays its own time
            add("kill after the others expired",row(1,0,0,0));
         }
         else if(frame == 340)
         {
            trace("KF frame 340: rows " + rows());
            if(rows() != 1)
            {
               failures.push("a row added 40 frames ago is gone (rows " + rows() + ")");
            }
            weapons();
            finish(failures.length ? "fail: " + failures.join("; ") : "pass");
         }
         if(frame % 20 == 0)
         {
            trace("KF frame " + frame + ": rows " + rows());
         }
      }

      // A death by a trap that belongs to nobody (exe patch 602), which the game tells as a suicide: the
      // trap's picture and the victim's name, no other name and no skull.
      private function nobodysTrap() : void
      {
         var data:Object = row(2,0,0,0,3);
         data.who_name = "victim";
         data.object_icon = 35;
         data.nobodys_trap = 1;
         add("nobody's trap",data);
         var item:Object = Object(list.getChildAt(list.numChildren - 1)).logItem;
         var shown:String = "[" + item.who_name.text + "] frame " + item.object_icon.currentFrame + " cause " + item.extra_icon.currentFrame + " [" + item.victim_name.text + "]";
         trace("KF nobody's trap: " + shown);
         if(shown != "[] frame 36 cause 1 [victim]")
         {
            failures.push("nobody's trap: " + shown);
         }
      }

      // A kill row for every weapon icon a config may name (ui_desc/combat_log_icon: 0.26g's 0 to 52, the
      // ported weapons' from 53 on) up to 101: icon i shows frame i + 1 of object_icon, or past the clip's
      // frames the bitmap CombatLogWeapon<i> in its place (the clip hidden) when the movie has that
      // class, else the clip's last frame; the weapon right after the killer, within the row, the victim
      // after it. And the battery strike's icon (exe patch 143): 200, the bitmap CombatLogBatteryIcon.
      private function weapons() : void
      {
         var bitmaps:int = 0;
         var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
         var icons:Array = [];
         for(var n:int = 0; n <= 101; n++)
         {
            icons.push(n);
         }
         icons.push(BATTERY_ICON);
         for each(var icon:int in icons)
         {
            var data:Object = row(1,0,0,0);
            data.object_icon = icon;
            try
            {
               list.addItem(data);
            }
            catch(e:Error)
            {
               failures.push("icon " + icon + " threw " + e.message);
               continue;
            }
            var item:Object = Object(list.getChildAt(list.numChildren - 1)).logItem;
            var clip:MovieClip = item.object_icon;
            var mark:DisplayObject = clip;
            var shown:String = clip.visible ? "frame " + clip.currentFrame : "no frame";
            for(var i:int = 0; i < item.numChildren; i++)
            {
               var bitmap:Bitmap = item.getChildAt(i) as Bitmap;
               if(bitmap && bitmap.bitmapData && /^CombatLog(Weapon|BatteryIcon)/.test(getQualifiedClassName(bitmap.bitmapData)))
               {
                  shown += ", " + getQualifiedClassName(bitmap.bitmapData) + " " + bitmap.width + "x" + bitmap.height + " at y " + bitmap.y;
                  mark = bitmap;
                  bitmaps++;
               }
            }
            var name:String = icon == BATTERY_ICON ? "CombatLogBatteryIcon" : "CombatLogWeapon" + icon;
            var want:String = icon >= clip.totalFrames && domain.hasDefinition(name) ? "no frame, " + name : "frame " + Math.min(icon + 1,clip.totalFrames);
            if(shown.indexOf(want) != 0 || shown.indexOf(",",want.length) >= 0)
            {
               failures.push("icon " + icon + ": " + shown + " (want " + want + ")");
            }
            var after:Number = item.who_name.x + item.who_name.width + 5;
            var at:Rectangle = mark.getBounds(DisplayObject(item));
            if(at.width > 0 && (Math.abs(at.left - after) > 0.5 || at.top < 0 || item.victim_name.x < at.right + 5 - 0.5))
            {
               failures.push("icon " + icon + ": the weapon at " + at + " (killer to " + after + ", victim at " + item.victim_name.x + ")");
            }
            if(icon >= 53)
            {
               trace("KF icon " + icon + ": " + shown);
            }
         }
         trace("KF icons 0 to 101 and " + BATTERY_ICON + ": " + bitmaps + " bitmaps");
      }

      private function finish(result:String) : void
      {
         removeEventListener(Event.ENTER_FRAME,this.tick);
         trace("KF RESULT " + result);
         fscommand("quit");
      }
   }
}
