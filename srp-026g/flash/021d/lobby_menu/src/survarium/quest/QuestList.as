package survarium.quest
{
   import com.greensock.TweenLite;
   import flash.display.MovieClip;
   import flash.events.Event;
   import flash.text.TextField;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ScrollingList;
   import scaleform.clik.core.UIComponent;
   import scaleform.clik.data.DataProvider;
   import scaleform.clik.events.ButtonEvent;
   import scaleform.clik.events.ListEvent;
   import scaleform.clik.interfaces.IDataRenderer;
   import survarium.data.LocalizationData;
   
   public class QuestList extends UIComponent implements IDataRenderer
   {
      
      public var list:ScrollingList;
      
      public var textFieldLabel:TextField;
      
      public var background:MovieClip;
      
      public var border_left:Button;
      
      public var arrow:MovieClip;
      
      private var _data:Array = [];
      
      public function QuestList()
      {
         super();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         this.textFieldLabel.defaultTextFormat = this.textFieldLabel.getTextFormat();
         LocalizationData.addTextField(this.textFieldLabel,"quests");
         this.arrow.mouseEnabled = false;
         this.border_left.addEventListener(ButtonEvent.CLICK,this.onRenderReaction);
         this.list.addEventListener(ListEvent.ITEM_CLICK,this.filterExternal);
      }
      
      public function filterExternal(param1:ListEvent) : void
      {
         trace("Ql::filterExternal");
      }
      
      protected function onRenderReaction(param1:Event) : void
      {
         this.arrow.scaleX *= -1;
         layoutData.offsetH -= 88 * this.arrow.scaleX;
         TweenLite.to(this,0.2,{"x":x - 88 * this.arrow.scaleX});
      }
      
      public function set data(param1:Object) : void
      {
         this._data = param1 as Array;
         invalidateData();
      }
      
      public function get data() : Object
      {
         return this._data;
      }
      
      override protected function draw() : void
      {
         var _loc1_:int = 0;
         super.draw();
         if(isInvalid(InvalidationType.DATA) && Boolean(this._data))
         {
            visible = this._data.length > 1;
            _loc1_ = Math.min(this._data.length,4) * this.list.rowHeight + 63;
            this.border_left.height = _loc1_ - 5;
            this.background.height = _loc1_;
            this.arrow.y = (_loc1_ - this.arrow.height) / 2;
            this.list.height = Math.min(this._data.length,4) * this.list.rowHeight + this.list.margin * 2;
            this.list.dataProvider = new DataProvider(this._data);
         }
      }
   }
}

