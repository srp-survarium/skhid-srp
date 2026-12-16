package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.events.Event;
   import flash.events.TimerEvent;
   import flash.external.ExternalInterface;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.utils.Timer;
   import survarium.data.LocalizationData;

   // A check only applies to the spelling the server saw. Enter can request
   // a check or wait for the pending one. A new edit withdraws that intent.
   public class InlineNickname extends InlineKitName
   {
      private static const EDITING:String = "editing";
      private static const CHECKING:String = "checking";
      private static const SUBMITTING:String = "submitting";
      private static const AVAILABLE:String = "available";

      private var phase:String = EDITING;
      private var debounce:Timer;
      private var timeout:Timer;
      private var feedback:TextField = new TextField();

      public function InlineNickname(host:DisplayObjectContainer, row:DisplayObject, current:String,
                                     delay:uint, failedDelay:uint)
      {
         super(host,row,255,current,false,changeName,20);
         name = "nicknameRename";
         debounce = new Timer(delay,1);
         timeout = new Timer(failedDelay,1);
         debounce.addEventListener(TimerEvent.TIMER,check);
         timeout.addEventListener(TimerEvent.TIMER,failed);
         input.addEventListener(Event.CHANGE,edited);
         feedback.defaultTextFormat = new TextFormat("Calibri",14,0xffb49a,true,null,null,null,null,"center");
         feedback.embedFonts = true;
         feedback.mouseEnabled = feedback.selectable = false;
         feedback.background = true;
         feedback.backgroundColor = 0x151211;
         feedback.y = 31;
         feedback.width = input.width;
         feedback.wordWrap = true;
         feedback.autoSize = "left";
         feedback.visible = false;
         addChild(feedback);
      }

      private static function changeName(value:String) : void
      {
         ExternalInterface.call("change_player_nickname",value,uint(0));
      }

      private function edited(e:Event) : void
      {
         phase = EDITING;
         debounce.reset();
         timeout.reset();
         feedback.visible = false;
         if(valid() && input.text != original) debounce.start();
      }

      private function check(e:TimerEvent = null) : void
      {
         debounce.reset();
         phase = e == null ? SUBMITTING : CHECKING;
         feedback.text = "…";
         feedback.visible = true;
         timeout.reset();
         timeout.start();
         ExternalInterface.call("request_nickname_validation",input.text);
      }

      override protected function submit() : void
      {
         switch(phase)
         {
            case AVAILABLE: super.submit(); break;
            case CHECKING: phase = SUBMITTING; break;
            case EDITING: check(); break;
         }
      }

      private function failed(e:TimerEvent) : void
      {
         validated(false,input.text,null);
      }

      public function validated(result:Boolean, checked:String, reason:String) : void
      {
         if(input.text != checked || (phase != CHECKING && phase != SUBMITTING)) return;
         timeout.reset();
         feedback.visible = !result;
         if(!result)
         {
            phase = EDITING;
            feedback.text = reason ? reason : LocalizationData.getName("st_change_name_error");
         }
         else if(phase == SUBMITTING) super.submit();
         else phase = AVAILABLE;
      }

      override protected function cancel() : void
      {
         debounce.reset();
         timeout.reset();
         super.cancel();
      }
   }
}
