package survarium.messages
{
   import flash.display.MovieClip;
   import flash.external.ExternalInterface;
   import flash.filters.DropShadowFilter;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import scaleform.clik.events.ButtonEvent;
   import survarium.controls.Message;
   import survarium.data.LocalizationData;
   
   public class MessageAskReroll extends MessageAccept
   {
      
      public var _text:TextField = new TextField();
      
      public var _goldIcon:MovieClip = new CoinsIcon();
      
      public var _CountPrice:TextField = new TextField();
      
      public var background:MovieClip = new MessagePaperBackground();
      
      public function MessageAskReroll()
      {
         super();
         this.background.gotoAndStop(2);
         addChild(this.background);
         this.background.width = 265;
         var _loc1_:Array = [new DropShadowFilter(2,45,0,1,3,3)];
         var _loc2_:TextFormat = new TextFormat("Calibri",16,16777215);
         _loc2_.align = TextFormatAlign.CENTER;
         this._text.x = 5 + 25;
         this._text.y = 30;
         this._text.width = 200;
         this._text.defaultTextFormat = _loc2_;
         this._text.filters = _loc1_;
         addChild(this._text);
         this._text.selectable = false;
         this._CountPrice.x = 64 + 25;
         this._CountPrice.y = 53;
         this._CountPrice.width = 60;
         this._CountPrice.height = 30;
         this._CountPrice.defaultTextFormat = _loc2_;
         this._CountPrice.filters = _loc1_;
         addChild(this._CountPrice);
         this._CountPrice.selectable = false;
         this._goldIcon.x = 128 + 25;
         this._goldIcon.y = 62;
         addChild(this._goldIcon);
         yesBtn.x = 13;
         yesBtn.y = 100;
         addChild(yesBtn);
         noBtn.x = this.background.width - noBtn.width - 13;
         noBtn.y = yesBtn.y;
         addChild(noBtn);
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         this._text.text = LocalizationData.getName("message_reroll_text");
         if(_data)
         {
            this._goldIcon.gotoAndStop(1);
            this._CountPrice.text = _data.price;
         }
      }
      
      override protected function ohNo(param1:ButtonEvent) : void
      {
         Message.onClick(_id,"no");
         parent.removeChild(this);
      }
      
      override protected function ohYes(param1:ButtonEvent) : void
      {
         Message.onClick(_id,"yes",_data);
         ExternalInterface.call("reroll_ok_clicked");
         parent.removeChild(this);
      }
   }
}

