package
{
   import flash.display.Loader;
   import flash.display.Sprite;
   import flash.display.StageAlign;
   import flash.display.StageScaleMode;
   import flash.events.Event;
   import flash.events.UncaughtErrorEvent;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;
   import flash.system.fscommand;
   import flash.utils.getTimer;

   // The overdose's look (docs/notes/medicines.md, "The overdose's look") with the hud movie's own
   // class (survarium.controls.OverdoseView), placed as HUD places it, fed as the exe feeds it
   // (root.srp_overdose(level) at each beat, root.srp_overdose_end at the end).
   // - mode "check" (the default), on a made-up clock: clear before; a beat shows it; its pulse
   //   two thumps that fall; the tunnel narrower and the glare brighter as the level grows, narrower
   //   at a beat's peak than between beats; no beat told for 2 s clears it; the end clears it at
   //   once; a beat after the end shows it again. Prints "OVERDOSE ..." lines, ends with
   //   "OVERDOSE RESULT pass" or "OVERDOSE RESULT fail: ...".
   // - mode "stills": over a backdrop (-Pbackdrop=<png>), each of "OVERDOSE still <name>" held
   //   for check.sh's capture: none, the start between beats, the start at a beat's peak, the full
   //   at a beat's peak.
   public class OverdoseHarness extends Sprite
   {
      private var loader:Loader = new Loader();

      private var View:Class;

      private var view:Object;

      private var failures:Array = [];

      private var mode:String;

      private var stills:Array = [["none",NaN,0],["start",0,400],["start-beat",0,30],["full-beat",1,30]];

      private var still:int = -1;

      private var shown:int = 0;

      public function OverdoseHarness()
      {
         stage.scaleMode = StageScaleMode.NO_SCALE;
         stage.align = StageAlign.TOP_LEFT;
         mode = loaderInfo.parameters.mode || "check";
         loader.contentLoaderInfo.addEventListener(Event.INIT,this.loaded);
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void
         {
            e.preventDefault();
         });
         loader.load(new URLRequest(loaderInfo.parameters.movie || "hud.swf"),new LoaderContext(false,new ApplicationDomain()));
      }

      private function fail(what:String) : void
      {
         failures.push(what);
         trace("OVERDOSE FAIL " + what);
      }

      private function loaded(e:Event) : void
      {
         View = loader.contentLoaderInfo.applicationDomain.getDefinition("survarium.controls.OverdoseView") as Class;
         if(mode == "stills" && loaderInfo.parameters.backdrop)
         {
            var back:Loader = new Loader();
            back.load(new URLRequest(loaderInfo.parameters.backdrop));
            addChild(back);
         }
         view = new View();
         addChild(view as Sprite);
         view.place(stage.stageWidth,stage.stageHeight);
         if(mode == "stills")
         {
            addEventListener(Event.ENTER_FRAME,this.stillFrame);
            return;
         }
         check();
      }

      private function check() : void
      {
         var p:Function = View.pulseAt;
         var open:Function = View.openAt;
         var glare:Function = View.glareAt;
         if(view.on || Sprite(view).visible)
         {
            fail("shown before any beat");
         }
         view.beat(0,1000);
         if(!view.on || !Sprite(view).visible)
         {
            fail("a beat did not show it");
         }
         trace("OVERDOSE pulse 0/100/170/250/600 ms: " + [p(0),p(100),p(170),p(250),p(600)].map(round).join(" "));
         if(!(p(0) > p(100) && p(170) > p(150) && p(600) < 0.1))
         {
            fail("the pulse is not two falling thumps");
         }
         trace("OVERDOSE open 0/0.5/1, at a beat: " + [open(0,0),open(0.5,0),open(1,0),open(0,1),open(1,1)].map(round).join(" "));
         if(!(open(0,0) > open(0.5,0) && open(0.5,0) > open(1,0) && open(0,1) < open(0,0) && open(1,1) > 0))
         {
            fail("the tunnel does not narrow with the level and the beat");
         }
         trace("OVERDOSE glare 0/1 between, at a beat: " + [glare(0,0),glare(1,0),glare(0,1),glare(1,1)].map(round).join(" "));
         if(!(glare(1,1) > glare(0,1) && glare(0,1) > glare(0,0) && glare(1,1) <= View.GLARE + 1e-6))
         {
            fail("the glare does not grow with the level and the beat");
         }
         view.update(1000 + View.STALE_MS - 1);
         if(!view.on)
         {
            fail("cleared before 2 s without a beat");
         }
         view.update(1000 + View.STALE_MS + 1);
         if(view.on || Sprite(view).visible)
         {
            fail("not cleared 2 s after the last beat");
         }
         view.beat(0.5,5000);
         view.end();
         if(view.on || Sprite(view).visible)
         {
            fail("the end did not clear it");
         }
         view.beat(1,6000);
         if(!view.on || view.level != 1)
         {
            fail("a beat after the end did not show it");
         }
         view.beat(7,6500);
         if(view.level != 1)
         {
            fail("a level past 1 is not 1");
         }
         view.end();
         trace("OVERDOSE RESULT " + (failures.length ? "fail: " + failures.join("; ") : "pass"));
         fscommand("quit");
      }

      private static function round(x:Number, ..._) : Number
      {
         return Math.round(x * 1000) / 1000;
      }

      // Each still: its beat told so that its moment is `after` ms past it, then held for capture.
      private function stillFrame(e:Event) : void
      {
         var now:int = getTimer();
         if(still >= 0 && now - shown < 1500)
         {
            // held at its moment: told again each frame as `after` ms ago
            if(!isNaN(stills[still][1]))
            {
               view.beat(stills[still][1],now - stills[still][2]);
            }
            return;
         }
         still++;
         if(still >= stills.length)
         {
            removeEventListener(Event.ENTER_FRAME,this.stillFrame);
            trace("OVERDOSE RESULT pass");
            fscommand("quit");
            return;
         }
         shown = now;
         view.end();
         if(!isNaN(stills[still][1]))
         {
            view.beat(stills[still][1],now - stills[still][2]);
         }
         trace("OVERDOSE still " + stills[still][0]);
      }
   }
}
