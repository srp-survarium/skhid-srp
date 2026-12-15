package survarium.messages
{
   import fl.transitions.easing.Strong;
   import flash.display.MovieClip;
   import flash.text.TextField;
   import scaleform.clik.constants.InputValue;
   import scaleform.clik.constants.NavigationCode;
   import scaleform.clik.controls.Button;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.InputEvent;
   import scaleform.clik.motion.Tween;
   import scaleform.clik.ui.InputDetails;
   import survarium.controls.Message;
   import survarium.data.LocalizationData;
   
   public class MessageFactionUnlock extends SimpleMessage
   {
      
      public var yesBtn:Button;
      
      public var textFieldLabel:TextField;
      
      public var textFieldSender:TextField;
      
      public var icon:MovieClip;
      
      public var icon_left:MovieClip;
      
      public var icon_right:MovieClip;
      
      public var background:MovieClip;
      
      protected var message_id:uint;
      
      protected var message_type:uint;
      
      protected var _tweens:Array = [];
      
      public function MessageFactionUnlock()
      {
         super();
         addEventListener(InputEvent.INPUT,this.handleInput,false,0,true);
      }
      
      override public function get height() : Number
      {
         return 414;
      }
      
      override public function get width() : Number
      {
         return 581;
      }
      
      override public function handleInput(param1:InputEvent) : void
      {
         var _loc2_:InputDetails = param1.details;
         var _loc3_:uint = _loc2_.controllerIndex;
         switch(_loc2_.navEquivalent)
         {
            case NavigationCode.ENTER:
               if(_loc2_.value == InputValue.KEY_UP)
               {
                  trace("YES!!");
                  this.ohYes(null);
                  param1.handled = true;
               }
         }
      }
      
      override protected function configUI() : void
      {
         LocalizationData.addButton(this.yesBtn,"ok");
         this.message_id = _data.id;
         this.message_type = _data.type;
         this.textFieldLabel.defaultTextFormat = this.textFieldLabel.getTextFormat();
         this.textFieldSender.defaultTextFormat = this.textFieldSender.getTextFormat();
         this.textFieldLabel.text = _data.text;
         this.textFieldSender.text = _data.label;
         var _loc1_:uint = 12500;
         this.icon.x = 231.85;
         this.icon.y = 110.75;
         this.icon.scaleX = 0.623291015625;
         this.icon.scaleY = 0.623291015625;
         this.icon.alpha = 0.140625;
         this.icon_right.x = 319.1;
         this.icon_right.y = -150.25;
         this.icon_right.scaleX = 2.5380859375;
         this.icon_right.scaleY = 2.5380859375;
         this.icon_right.alpha = 0.12109375;
         this.icon_left.x = -105.2;
         this.icon_left.y = -25.45;
         this.icon_left.scaleX = 1.5803680419921875;
         this.icon_left.scaleY = 1.5803680419921875;
         this.icon_left.alpha = 0.1015625;
         var _loc2_:Object = {
            "ease":Strong.easeOut,
            "onComplete":this.endTween
         };
         this._tweens[0] = new Tween(_loc1_,this.icon,{
            "x":141.95,
            "y":0.35,
            "scaleX":1.4284820556640625,
            "scaleY":1.4284820556640625,
            "alpha":0.0703125
         },_loc2_);
         this._tweens[1] = new Tween(_loc1_,this.icon_right,{
            "x":383,
            "y":56.5,
            "scaleX":1.0101318359375,
            "scaleY":1.0101318359375,
            "alpha":0.1796875
         },_loc2_);
         this._tweens[2] = new Tween(_loc1_,this.icon_left,{
            "x":39.4,
            "y":110.55,
            "scaleX":0.5766448974609375,
            "scaleY":0.5766448974609375,
            "alpha":0.12109375
         },_loc2_);
         super.configUI();
         this.icon_left.gotoAndStop(_data.faction_id);
         this.icon_right.gotoAndStop(_data.faction_id);
         this.icon.gotoAndStop(_data.faction_id);
         this.background.gotoAndStop(_data.faction_id);
         this.yesBtn.addEventListener(ButtonEvent.CLICK,this.ohYes,false,0,true);
         this.yesBtn.y -= 5;
      }
      
      protected function endTween(param1:*) : void
      {
      }
      
      protected function ohYes(param1:ButtonEvent) : void
      {
         removeEventListener(InputEvent.INPUT,this.handleInput);
         Message.onClick(_id,"yes",_data);
         parent.removeChild(this);
      }
   }
}

