package
{
   import flash.display.*;
   import flash.events.*;
   import flash.net.URLRequest;
   import flash.system.*;

   public class ReplayControlsHarness extends Sprite
   {
      private var loader:Loader = new Loader();
      private var frame:int = 0;
      private var seeks:int = 0;

      public function ReplayControlsHarness()
      {
         addChild(loader);
         loader.load(new URLRequest("replay.swf"),new LoaderContext(false,new ApplicationDomain()));
         addEventListener(Event.ENTER_FRAME,tick);
      }

      private function require(ok:Boolean, message:String) : void
      {
         if(!ok) throw new Error(message);
      }

      private function markers(times:Array) : Array
      {
         var rows:Array = [];
         for each(var time:Number in times) rows.push({label:"mark " + rows.length,time:time});
         return rows;
      }

      private function tick(e:Event) : void
      {
         var ui:* = loader.content;
         if(!ui || !ui.slider || !ui.slider.thumb || ++frame < 3) return;
         try
         {
            if(frame == 3)
            {
               ui.slider.addEventListener("valueChange",function(event:Event):void { seeks++; });
               ui.set_match_time(1000);
               ui.set_markers_list([]);
               ui.set_position(0);
               require(!ui.btn_start.enabled && ui.btn_end.enabled,"empty list, start");
               require(!ui.btn_previous_label.enabled && !ui.btn_next_label.enabled,"empty marker buttons");
               ui.set_position(1000);
               require(ui.btn_start.enabled && !ui.btn_end.enabled,"end");
               ui.set_markers_list(markers([400,100,200,200,900]));
               for each(var step:Array in [[50,-1],[100,1],[850,3],[900,4],[200,3],[0,-1]])
               {
                  ui.set_position(step[0]);
                  require(ui.labelsBar.selectedIndex == step[1],"unsorted markers at " + step[0]);
               }
               ui.set_markers_list(markers([0,300]));
               require(ui.labelsBar.selectedIndex == 0 && ui.btn_next_label.enabled,"replacement");
               ui.set_position(500);
               ui.set_play_state(false);
               require(ui.slider.position == 500 && !ui.btn_play.selected,"pause and position");
               ui.set_play_state(true);
               require(ui.btn_play.selected,"resume");
               require(seeks == 0,"native playback produces no viewer seek events");
               ui.slider.thumb.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN,true));
               ui.set_position(990);
               require(ui.inDrag && ui.slider.position == 500,"drag holds the thumb");
               stage.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_UP,true));
               require(!ui.inDrag && seeks == 1,"releasing the thumb commits its seek");
               ui.set_position(100);
               ui.set_position(300);
               ui.srp_key("tick_forward");
               require(ui.slider.position == 350,"keyboard sees the latest reported position");
               ui.set_position(500);
            }
            else
            {
               var half:Number = ui.slider.thumb.x;
               ui.set_position(100);
               ui.set_position(960);
               ui.slider.validateNow();
               require(ui.slider.thumb.x > half,"thumb shows the latest playback position after validation");
               ui.btn_start.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OVER));
               require(ui.btn_start.state == "over","hover state");
               ui.set_position(750);
               require(ui.slider.position == 750 && ui.btn_start.state == "over","playback preserves hovered control");
               trace("REPLAY RESULT pass");
               removeEventListener(Event.ENTER_FRAME,tick);
            }
         }
         catch(error:Error)
         {
            trace("REPLAY RESULT fail " + error);
            removeEventListener(Event.ENTER_FRAME,tick);
         }
      }
   }
}
