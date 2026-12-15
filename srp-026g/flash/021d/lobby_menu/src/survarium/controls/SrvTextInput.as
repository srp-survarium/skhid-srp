package survarium.controls
{
   import flash.events.Event;
   import flash.events.KeyboardEvent;
   import flash.events.TextEvent;
   import flash.external.ExternalInterface;
   import scaleform.clik.controls.TextInput;
   
   public class SrvTextInput extends TextInput
   {
      
      private var _last_input:int = 0;
      
      public function SrvTextInput()
      {
         super();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         textField.addEventListener(Event.CHANGE,this.play_input_sound,false,0,true);
         textField.addEventListener(TextEvent.TEXT_INPUT,this.play_input_sound,false,0,true);
         textField.addEventListener(KeyboardEvent.KEY_DOWN,this.play_input_sound,false,0,true);
      }
      
      private function play_input_sound(param1:Event) : void
      {
         var ke:KeyboardEvent = null;
         var event:Event = param1;
         var playSound:Function = function():*
         {
            ExternalInterface.call("sound_play",4);
         };
         if(event.type == TextEvent.TEXT_INPUT)
         {
            this._last_input = textField.caretIndex;
         }
         else if(event.type == Event.CHANGE)
         {
            if(this._last_input != textField.caretIndex)
            {
               playSound();
            }
            this._last_input = textField.caretIndex;
         }
         else if(event.type == KeyboardEvent.KEY_DOWN)
         {
            ke = event as KeyboardEvent;
            if(ke.keyCode == 46 && textField.caretIndex <= textField.length - 1)
            {
               ExternalInterface.call("sound_play",8);
               this._last_input = textField.caretIndex;
            }
            else if(ke.keyCode == 8 && textField.caretIndex >= 1)
            {
               ExternalInterface.call("sound_play",8);
               this._last_input = textField.caretIndex - 1;
            }
            else if((ke.keyCode == 37 || ke.keyCode == 36) && textField.caretIndex >= 1)
            {
               playSound();
            }
            else if((ke.keyCode == 39 || ke.keyCode == 35) && textField.caretIndex <= textField.length - 1)
            {
               playSound();
            }
         }
         else
         {
            playSound();
         }
      }
   }
}

